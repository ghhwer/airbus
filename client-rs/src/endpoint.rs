//! Resolve the Airbus HTTP endpoint from the environment.
//!
//! Env layer: `AIRBUS_URL` (`http(s)://host[:port]`), else `http://127.0.0.1:9098`.
//! Process [`crate::configure`] sits above this.

use std::env;
use url::Url;

const DEFAULT_HTTP_BASE: &str = "http://127.0.0.1:9098";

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
    Ok(DEFAULT_HTTP_BASE.to_string())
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
