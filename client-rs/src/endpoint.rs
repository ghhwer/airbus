//! Resolve the Airbus HTTP endpoint from the environment.
//!
//! Precedence: `AIRBUS_URL` (`http(s)://host[:port]`), else
//! `AIRBUS_HOST` / `AIRBUS_PORT` as `http://host:port`, else
//! `http://127.0.0.1:9098`.

use std::env;
use url::Url;

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_HTTP_PORT: u16 = 9098;

pub fn airbus_http_base() -> Result<String, String> {
    if let Ok(url) = env::var("AIRBUS_URL") {
        let url = url.trim();
        if !url.is_empty() {
            if !url.starts_with("http://") && !url.starts_with("https://") {
                return Err(format!(
                    "AIRBUS_URL must be http(s)://… (got {url:?}); example: http://127.0.0.1:9098"
                ));
            }
            return normalize_http_base(url);
        }
    }
    let host = env::var("AIRBUS_HOST").unwrap_or_else(|_| DEFAULT_HOST.to_string());
    let port = env::var("AIRBUS_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_HTTP_PORT);
    Ok(format!("http://{host}:{port}"))
}

pub fn normalize_http_base(url: &str) -> Result<String, String> {
    let parsed = Url::parse(url).map_err(|e| e.to_string())?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(format!("HTTP Airbus URL must be http(s)://… (got {url:?})"));
    }
    let host = parsed.host_str().ok_or_else(|| "missing host".to_string())?;
    let mut out = format!("{}://{}", parsed.scheme(), host);
    if let Some(port) = parsed.port() {
        out.push(':');
        out.push_str(&port.to_string());
    }
    Ok(out)
}

pub fn http_base_to_ws_url(http_base: &str) -> Result<String, String> {
    let parsed = Url::parse(http_base).map_err(|e| e.to_string())?;
    let scheme = if parsed.scheme() == "https" { "wss" } else { "ws" };
    let host = parsed.host_str().ok_or_else(|| "missing host".to_string())?;
    let mut out = format!("{scheme}://{host}");
    if let Some(port) = parsed.port() {
        out.push(':');
        out.push_str(&port.to_string());
    }
    out.push_str("/rpc/ws");
    Ok(out)
}

pub fn tcp_peer_from_http_base(http_base: &str) -> Result<(String, u16), String> {
    let parsed = Url::parse(http_base).map_err(|e| e.to_string())?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "missing host".to_string())?
        .to_string();
    let port = parsed
        .port()
        .unwrap_or(if parsed.scheme() == "https" { 443 } else { 80 });
    Ok((host, port))
}
