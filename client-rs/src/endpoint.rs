//! Resolve the Airbus endpoint from the environment.
//!
//! Precedence: `AIRBUS_URL`, else `AIRBUS_HOST` / `AIRBUS_PORT`.
//!
//! `AIRBUS_URL` may be `http://host:9098` / `https://host` (preferred) or legacy `host:port`.

use std::env;
use url::Url;

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_TCP_PORT: u16 = 9097;

/// Parse `host:port` into a host/port pair.
pub fn parse_endpoint(url: &str) -> Result<(String, u16), String> {
    let (host, port_s) = url.rsplit_once(':').ok_or_else(|| {
        format!("Airbus endpoint must be host:port (got {url:?}); example: 127.0.0.1:9097")
    })?;
    if host.is_empty() {
        return Err(format!(
            "Airbus endpoint must be host:port (got {url:?}); example: 127.0.0.1:9097"
        ));
    }
    let port: u16 = port_s.parse().map_err(|_| {
        format!("Airbus endpoint must be host:port (got {url:?}); example: 127.0.0.1:9097")
    })?;
    Ok((host.to_string(), port))
}

pub fn airbus_http_base() -> Option<String> {
    let url = env::var("AIRBUS_URL").ok()?;
    let url = url.trim();
    if url.starts_with("http://") || url.starts_with("https://") {
        Some(normalize_http_base(url).ok()?)
    } else {
        None
    }
}

pub fn airbus_endpoint() -> Result<(String, u16), String> {
    if let Ok(url) = env::var("AIRBUS_URL") {
        let url = url.trim();
        if !url.is_empty() && !url.starts_with("http://") && !url.starts_with("https://") {
            return parse_endpoint(url);
        }
    }
    let host = env::var("AIRBUS_HOST").unwrap_or_else(|_| DEFAULT_HOST.to_string());
    let port = env::var("AIRBUS_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_TCP_PORT);
    Ok((host, port))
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
    out.push_str("/ws");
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
