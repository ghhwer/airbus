//! WebSocket session delivery for `on_event`, independent of queue dispatch mode.
use super::ListenerRegistration;
use crate::proto::payloads::{
    ListenerEventParams, ListenerEventParamsId, QueueName,
};
use crate::proto::rpc;
use crate::runtime::sessions::SessionRegistry;
use crate::runtime::UuidV7;
use serde_json::Value;
use std::time::Duration;

pub(super) fn deliver_event(
    sessions: &SessionRegistry,
    listener: &ListenerRegistration,
    queue: &str,
    event_id: UuidV7,
    event: &Value,
) -> Result<(), String> {
    let params = ListenerEventParams {
        queue: QueueName::try_from(queue).map_err(|e| e.to_string())?,
        id: ListenerEventParamsId::try_from(event_id.to_string()).map_err(|e| e.to_string())?,
        event: serde_json::from_value(event.clone()).map_err(|e| e.to_string())?,
    };
    let request_id = Value::from(1);
    let payload = rpc::request_with_params(
        "on_event",
        serde_json::to_value(params).map_err(|e| e.to_string())?,
        request_id.clone(),
    );
    let body = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let timeout = Duration::from_secs(2).min(listener.exhaustion_timeout);
    sessions.deliver(&listener.session_id, &body, request_id, timeout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::sessions::run_websocket_session;
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;
    use tungstenite::{accept, connect, Message};

    #[test]
    fn delivers_on_event_over_websocket_session() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let sessions = SessionRegistry::new();
        let sessions_accept = sessions.clone();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let ws = accept(stream).unwrap();
            run_websocket_session(ws, sessions_accept, |_| {});
        });

        let (mut ws, _) = connect(format!("ws://{addr}")).unwrap();
        let hello = match ws.read().unwrap() {
            Message::Text(t) => t,
            other => panic!("expected hello text, got {other:?}"),
        };
        let doc: Value = serde_json::from_str(&hello).unwrap();
        let session_id = doc["session_id"].as_str().unwrap().to_string();

        let registration = ListenerRegistration::new(
            UuidV7::generate(),
            session_id,
            3,
            Duration::from_secs(5),
            None,
        );

        let client = thread::spawn(move || {
            let msg = ws.read().unwrap();
            let Message::Text(text) = msg else {
                panic!("expected on_event text");
            };
            let req: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(req["method"], "on_event");
            let ack = serde_json::json!({
                "jsonrpc": "2.0",
                "id": req["id"],
                "result": {"status": "ok"}
            });
            ws.send(Message::Text(ack.to_string())).unwrap();
            let _ = ws.close(None);
        });

        deliver_event(
            &sessions,
            &registration,
            "jobs",
            UuidV7::generate(),
            &serde_json::json!({"n": 1}),
        )
        .unwrap();

        client.join().unwrap();
        server.join().unwrap();
    }
}
