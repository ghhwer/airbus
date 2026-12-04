/// Parse `host:port` or bare `port` (host defaults to `127.0.0.1`).
pub fn parse_listen(spec: &str) -> Result<(String, u16), String> {
    match spec.rfind(':') {
        None => {
            let port: u16 = spec
                .parse()
                .map_err(|_| format!("invalid port: {spec}"))?;
            Ok(("127.0.0.1".to_string(), port))
        }
        Some(colon) => {
            let mut host = spec[..colon].to_string();
            if host.is_empty() {
                host = "127.0.0.1".to_string();
            }
            let port: u16 = spec[colon + 1..]
                .parse()
                .map_err(|_| format!("invalid port in listen spec: {spec}"))?;
            Ok((host, port))
        }
    }
}
