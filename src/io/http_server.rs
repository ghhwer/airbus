//! Minimal HTTP server: static files, JSON-RPC at POST /rpc, WebSocket push at GET /rpc/ws.

use super::{log, net};
use crate::runtime::sessions::{run_websocket_session, SessionRegistry, SetReadTimeout};
use std::fs;
use std::io::{self, Cursor, Read, Write};
use std::net::TcpStream;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tungstenite::accept;

const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// Default cap for `POST /rpc` bodies (`AIRBUS_MAX_RPC_BODY_BYTES` overrides).
const DEFAULT_MAX_RPC_BODY_BYTES: usize = 1 * 1024 * 1024;

type HttpHeader = (String, String);
type ParsedHttpRequest = (String, String, Vec<HttpHeader>);

fn max_rpc_body_bytes() -> usize {
    std::env::var("AIRBUS_MAX_RPC_BODY_BYTES")
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_MAX_RPC_BODY_BYTES)
}

/// Bytes already read + remaining stream, so tungstenite can finish a WS handshake.
struct PrefixedStream {
    prefix: Cursor<Vec<u8>>,
    inner: TcpStream,
}

impl Read for PrefixedStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let from_prefix = self.prefix.read(buf)?;
        if from_prefix > 0 {
            return Ok(from_prefix);
        }
        self.inner.read(buf)
    }
}

impl Write for PrefixedStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl SetReadTimeout for PrefixedStream {
    fn set_read_timeout(&self, dur: Option<Duration>) -> io::Result<()> {
        self.inner.set_read_timeout(dur)
    }
}

/// Accept HTTP connections. `POST /rpc` → `on_rpc`; `GET /rpc/ws` → WebSocket sessions;
/// other `GET` → files under `resources`.
pub fn serve_http<F, C>(
    host: &str,
    port: u16,
    resources: &Path,
    on_rpc: F,
    sessions: SessionRegistry,
    on_session_closed: C,
) -> Result<(), String>
where
    F: Fn(&[u8]) -> String + Send + Sync + 'static,
    C: Fn(&str) + Send + Sync + 'static,
{
    let resources = fs::canonicalize(resources).map_err(|e| {
        format!(
            "resources path {}: {e}",
            resources.display()
        )
    })?;
    if !resources.is_dir() {
        return Err(format!(
            "resources path is not a directory: {}",
            resources.display()
        ));
    }

    let listener = net::BoundListener::bind(host, port).map_err(|e| e.to_string())?;
    log::info(&format!(
        "http listening on {}:{} (resources {})",
        listener.host(),
        listener.port(),
        resources.display()
    ));

    let on_rpc = Arc::new(on_rpc);
    let on_session_closed = Arc::new(on_session_closed);
    let resources = Arc::new(resources);

    loop {
        let stream = match listener.accept() {
            Ok(s) => s,
            Err(e) => {
                log::error(&e.to_string());
                continue;
            }
        };
        let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
        let _ = stream.set_write_timeout(Some(READ_TIMEOUT));

        let on_rpc = Arc::clone(&on_rpc);
        let on_closed = Arc::clone(&on_session_closed);
        let resources = Arc::clone(&resources);
        let sessions = sessions.clone();
        thread::spawn(move || {
            if let Err(e) =
                handle_connection(stream, &resources, on_rpc.as_ref(), sessions, on_closed.as_ref())
            {
                log::error(&e);
            }
        });
    }
}

fn handle_connection(
    mut stream: TcpStream,
    resources: &Path,
    on_rpc: &dyn Fn(&[u8]) -> String,
    sessions: SessionRegistry,
    on_session_closed: &dyn Fn(&str),
) -> Result<(), String> {
    let buffered = read_until_headers(&mut stream).map_err(|e| e.to_string())?;
    let header_end = find_header_end(&buffered).ok_or_else(|| "incomplete HTTP headers".to_string())?;
    let (method, path, headers) = parse_request_line_and_headers(&buffered[..header_end])
        .map_err(|e| e.to_string())?;
    let path_only = path.split('?').next().unwrap_or("/").to_string();

    if method == "GET" && path_only == "/rpc/ws" && is_websocket_upgrade(&headers) {
        let prefixed = PrefixedStream {
            prefix: Cursor::new(buffered),
            inner: stream,
        };
        let ws = accept(prefixed).map_err(|e| format!("websocket handshake failed: {e}"))?;
        run_websocket_session(ws, sessions, |session_id| on_session_closed(session_id));
        return Ok(());
    }

    let content_length = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse().ok())
        .unwrap_or(0usize);

    let max_body = max_rpc_body_bytes();
    if content_length > max_body {
        let response = http_response(
            413,
            "Payload Too Large",
            "text/plain; charset=utf-8",
            format!("request body exceeds {max_body} bytes\n").as_bytes(),
        );
        stream
            .write_all(&response)
            .map_err(|e| e.to_string())?;
        return Ok(());
    }

    let mut body = buffered[header_end..].to_vec();
    let mut chunk = [0u8; 4096];
    while body.len() < content_length {
        let n = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_length);

    let request = HttpRequest {
        method,
        path: path_only,
        body,
    };
    let response = dispatch(&request, resources, on_rpc);
    stream
        .write_all(&response)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn read_until_headers(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if find_header_end(&buf).is_some() {
            return Ok(buf);
        }
        if buf.len() > 64 * 1024 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "HTTP headers too large",
            ));
        }
    }
    Err(io::Error::new(
        io::ErrorKind::UnexpectedEof,
        "incomplete HTTP request",
    ))
}

fn parse_request_line_and_headers(header_bytes: &[u8]) -> io::Result<ParsedHttpRequest> {
    let text = String::from_utf8_lossy(header_bytes);
    let mut lines = text.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    Ok((method, path, headers))
}

fn is_websocket_upgrade(headers: &[(String, String)]) -> bool {
    let upgrade = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("upgrade"))
        .map(|(_, v)| v.as_str())
        .unwrap_or("");
    let connection = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("connection"))
        .map(|(_, v)| v.as_str())
        .unwrap_or("");
    upgrade.eq_ignore_ascii_case("websocket")
        && connection.to_ascii_lowercase().contains("upgrade")
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
}

struct HttpRequest {
    method: String,
    path: String,
    body: Vec<u8>,
}

fn dispatch(request: &HttpRequest, resources: &Path, on_rpc: &dyn Fn(&[u8]) -> String) -> Vec<u8> {
    let path = request.path.as_str();
    match (request.method.as_str(), path) {
        ("POST", "/rpc") => {
            let out = on_rpc(&request.body);
            if out.is_empty() {
                http_response(204, "No Content", "text/plain; charset=utf-8", b"")
            } else {
                http_response(
                    200,
                    "OK",
                    "application/json; charset=utf-8",
                    out.as_bytes(),
                )
            }
        }
        ("GET", _) | ("HEAD", _) => serve_static(resources, path, request.method == "HEAD"),
        _ => http_response(
            405,
            "Method Not Allowed",
            "text/plain; charset=utf-8",
            b"method not allowed\n",
        ),
    }
}

fn serve_static(resources: &Path, url_path: &str, head_only: bool) -> Vec<u8> {
    let rel = if url_path == "/" || url_path.is_empty() {
        "index.html"
    } else {
        url_path.trim_start_matches('/')
    };

    let Some(candidate) = safe_join(resources, rel) else {
        return http_response(403, "Forbidden", "text/plain; charset=utf-8", b"forbidden\n");
    };

    match fs::read(&candidate) {
        Ok(bytes) => {
            let ctype = content_type(&candidate);
            if head_only {
                http_response_headers_only(200, "OK", ctype, bytes.len())
            } else {
                http_response(200, "OK", ctype, &bytes)
            }
        }
        Err(_) => http_response(404, "Not Found", "text/plain; charset=utf-8", b"not found\n"),
    }
}

/// Resolve `rel` under `root`, rejecting `..` and escapes outside `root`.
pub fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut joined = PathBuf::new();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(s) => joined.push(s),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    let full = root.join(&joined);
    if full.exists() {
        let canon = fs::canonicalize(&full).ok()?;
        if canon.starts_with(root) {
            Some(canon)
        } else {
            None
        }
    } else {
        Some(full)
    }
}

fn content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn http_response(status: u16, reason: &str, content_type: &str, body: &[u8]) -> Vec<u8> {
    let mut out = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    out.extend_from_slice(body);
    out
}

fn http_response_headers_only(
    status: u16,
    reason: &str,
    content_type: &str,
    content_length: usize,
) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {content_length}\r\nConnection: close\r\n\r\n"
    )
    .into_bytes()
}

/// Handle a single already-parsed request (for unit tests).
pub fn handle_request_for_test<F>(
    method: &str,
    path: &str,
    body: &[u8],
    resources: &Path,
    on_rpc: F,
) -> Vec<u8>
where
    F: Fn(&[u8]) -> String,
{
    let request = HttpRequest {
        method: method.to_string(),
        path: path.to_string(),
        body: body.to_vec(),
    };
    dispatch(&request, resources, &on_rpc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_rpc_body_bytes_defaults_and_env() {
        let prev = std::env::var_os("AIRBUS_MAX_RPC_BODY_BYTES");
        std::env::remove_var("AIRBUS_MAX_RPC_BODY_BYTES");
        assert_eq!(max_rpc_body_bytes(), DEFAULT_MAX_RPC_BODY_BYTES);

        std::env::set_var("AIRBUS_MAX_RPC_BODY_BYTES", "4096");
        assert_eq!(max_rpc_body_bytes(), 4096);

        std::env::set_var("AIRBUS_MAX_RPC_BODY_BYTES", "0");
        assert_eq!(max_rpc_body_bytes(), DEFAULT_MAX_RPC_BODY_BYTES);

        std::env::set_var("AIRBUS_MAX_RPC_BODY_BYTES", "nope");
        assert_eq!(max_rpc_body_bytes(), DEFAULT_MAX_RPC_BODY_BYTES);

        match prev {
            Some(v) => std::env::set_var("AIRBUS_MAX_RPC_BODY_BYTES", v),
            None => std::env::remove_var("AIRBUS_MAX_RPC_BODY_BYTES"),
        }
    }
}
