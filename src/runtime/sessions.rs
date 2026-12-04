//! Client-initiated WebSocket sessions for push delivery (`on_event`).
use crate::io::log;
use crate::runtime::UuidV7;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::protocol::Message;
use tungstenite::WebSocket;

/// One outstanding delivery waiting for a JSON-RPC ack on the session socket.
struct PendingDelivery {
    request_id: Value,
    response_tx: SyncSender<Result<(), String>>,
}

enum SessionCommand {
    Deliver {
        body: Vec<u8>,
        request_id: Value,
        response_tx: SyncSender<Result<(), String>>,
    },
}

struct SessionEntry {
    cmd_tx: SyncSender<SessionCommand>,
}

/// Live WebSocket sessions keyed by `session_id` (from `/rpc/ws` hello).
#[derive(Clone, Default)]
pub struct SessionRegistry {
    inner: Arc<Mutex<HashMap<String, SessionEntry>>>,
}

impl SessionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn exists(&self, session_id: &str) -> bool {
        self.inner
            .lock()
            .map(|m| m.contains_key(session_id))
            .unwrap_or(false)
    }

    fn insert(&self, session_id: String, cmd_tx: SyncSender<SessionCommand>) {
        if let Ok(mut map) = self.inner.lock() {
            map.insert(session_id, SessionEntry { cmd_tx });
        }
    }

    pub fn remove(&self, session_id: &str) {
        if let Ok(mut map) = self.inner.lock() {
            map.remove(session_id);
        }
    }

    /// Test/helper session that acknowledges every delivery without a real socket.
    pub fn spawn_auto_ack_session(&self) -> String {
        let session_id = UuidV7::generate().to_string();
        let (cmd_tx, cmd_rx) = mpsc::sync_channel::<SessionCommand>(32);
        self.insert(session_id.clone(), cmd_tx);
        std::thread::spawn(move || {
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    SessionCommand::Deliver { response_tx, .. } => {
                        let _ = response_tx.send(Ok(()));
                    }
                }
            }
        });
        session_id
    }

    /// Test/helper session that records `on_event` payloads and acks them.
    pub fn spawn_recording_session(&self) -> (String, std::sync::mpsc::Receiver<Value>) {
        let session_id = UuidV7::generate().to_string();
        let (cmd_tx, cmd_rx) = mpsc::sync_channel::<SessionCommand>(32);
        let (event_tx, event_rx) = mpsc::sync_channel(32);
        self.insert(session_id.clone(), cmd_tx);
        std::thread::spawn(move || {
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    SessionCommand::Deliver {
                        body,
                        response_tx,
                        ..
                    } => {
                        if let Ok(text) = String::from_utf8(body) {
                            if let Ok(val) = serde_json::from_str::<Value>(&text) {
                                let _ = event_tx.send(val);
                            }
                        }
                        let _ = response_tx.send(Ok(()));
                    }
                }
            }
        });
        (session_id, event_rx)
    }

    /// Send a JSON-RPC request body and wait for a matching response frame.
    pub fn deliver(
        &self,
        session_id: &str,
        body: &[u8],
        request_id: Value,
        timeout: Duration,
    ) -> Result<(), String> {
        let cmd_tx = {
            let map = self.inner.lock().map_err(|_| "session registry poisoned")?;
            map.get(session_id)
                .map(|e| e.cmd_tx.clone())
                .ok_or_else(|| format!("session not found: {session_id}"))?
        };
        let (response_tx, response_rx) = mpsc::sync_channel(1);
        cmd_tx
            .send(SessionCommand::Deliver {
                body: body.to_vec(),
                request_id,
                response_tx,
            })
            .map_err(|_| format!("session closed: {session_id}"))?;
        match response_rx.recv_timeout(timeout) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err(format!("session ack timeout: {session_id}")),
            Err(RecvTimeoutError::Disconnected) => Err(format!("session disconnected: {session_id}")),
        }
    }
}

/// Stream types that can install a short read timeout (for multiplexing delivers).
pub trait SetReadTimeout {
    fn set_read_timeout(&self, dur: Option<Duration>) -> std::io::Result<()>;
}

impl SetReadTimeout for std::net::TcpStream {
    fn set_read_timeout(&self, dur: Option<Duration>) -> std::io::Result<()> {
        std::net::TcpStream::set_read_timeout(self, dur)
    }
}

/// Accept a WebSocket, assign a session id, run the I/O loop until disconnect.
pub fn run_websocket_session<S>(
    mut ws: WebSocket<S>,
    sessions: SessionRegistry,
    on_closed: impl FnOnce(&str),
) where
    S: std::io::Read + std::io::Write + SetReadTimeout + Send + 'static,
{
    let session_id = UuidV7::generate().to_string();
    let (cmd_tx, cmd_rx) = mpsc::sync_channel::<SessionCommand>(32);
    sessions.insert(session_id.clone(), cmd_tx);

    let hello = serde_json::json!({ "session_id": session_id });
    if let Err(e) = ws.send(Message::Text(hello.to_string())) {
        log::error(&format!("ws hello failed: {e}"));
        sessions.remove(&session_id);
        on_closed(&session_id);
        return;
    }
    log::info(&format!("ws session {session_id} connected"));

    // Allow short polls so we can mix inbound frames and delivery commands.
    if let Err(e) = ws
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(50)))
    {
        log::error(&format!("ws set_read_timeout: {e}"));
    }

    let mut pending: Option<PendingDelivery> = None;
    loop {
        // Prefer completing an outstanding delivery before taking another.
        if pending.is_none() {
            match cmd_rx.recv_timeout(Duration::from_millis(10)) {
                Ok(SessionCommand::Deliver {
                    body,
                    request_id,
                    response_tx,
                }) => {
                    let text = match String::from_utf8(body) {
                        Ok(t) => t,
                        Err(e) => {
                            let _ = response_tx.send(Err(format!("invalid utf8 payload: {e}")));
                            continue;
                        }
                    };
                    if let Err(e) = ws.send(Message::Text(text)) {
                        let _ = response_tx.send(Err(format!("ws send failed: {e}")));
                        break;
                    }
                    pending = Some(PendingDelivery {
                        request_id,
                        response_tx,
                    });
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }

        match ws.read() {
            Ok(Message::Text(text)) => {
                if let Some(slot) = pending.take() {
                    match crate::proto::rpc::validate_listener_ack(&text, &slot.request_id) {
                        Ok(()) => {
                            let _ = slot.response_tx.send(Ok(()));
                        }
                        Err(e) => {
                            let _ = slot.response_tx.send(Err(e));
                        }
                    }
                }
            }
            Ok(Message::Ping(data)) => {
                let _ = ws.send(Message::Pong(data));
            }
            Ok(Message::Pong(_)) | Ok(Message::Frame(_)) => {}
            Ok(Message::Binary(_)) => {
                log::warn("ws ignoring binary frame");
            }
            Ok(Message::Close(_)) => break,
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                // No inbound data this tick.
            }
            Err(e) => {
                log::error(&format!("ws read error on {session_id}: {e}"));
                break;
            }
        }
    }

    if let Some(slot) = pending.take() {
        let _ = slot
            .response_tx
            .send(Err(format!("session closed during delivery: {session_id}")));
    }
    sessions.remove(&session_id);
    on_closed(&session_id);
    log::info(&format!("ws session {session_id} closed"));
    let _ = ws.close(None);
}

