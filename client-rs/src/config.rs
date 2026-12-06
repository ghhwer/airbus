//! Process-wide Airbus endpoint defaults.

use crate::endpoint::normalize_http_base;
use std::sync::RwLock;
use std::time::Duration;

#[derive(Clone, Debug, Default)]
struct Defaults {
    url: Option<String>,
    timeout: Option<Duration>,
}

static DEFAULTS: RwLock<Defaults> = RwLock::new(Defaults {
    url: None,
    timeout: None,
});

/// Set process defaults used when [`crate::Client::from_env`] / [`crate::Queue::connect`]
/// omit an explicit URL.
///
/// Precedence: explicit constructor → `configure` → `AIRBUS_URL` → `http://127.0.0.1:9098`.
pub fn configure(url: Option<&str>, timeout: Option<Duration>) -> Result<(), String> {
    let mut guard = DEFAULTS.write().map_err(|_| "configure lock poisoned".to_string())?;
    if let Some(url) = url {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(format!(
                "Airbus URL must be http(s)://… (got {url:?}); example: http://127.0.0.1:9098"
            ));
        }
        guard.url = Some(normalize_http_base(url)?);
    }
    if let Some(timeout) = timeout {
        guard.timeout = Some(timeout);
    }
    Ok(())
}

/// Clear process defaults (tests).
pub fn reset_configure() {
    if let Ok(mut guard) = DEFAULTS.write() {
        *guard = Defaults::default();
    }
}

pub(crate) fn configured_timeout(default: Duration) -> Duration {
    DEFAULTS
        .read()
        .ok()
        .and_then(|g| g.timeout)
        .unwrap_or(default)
}

pub(crate) fn resolve_http_base(explicit: Option<&str>) -> Result<String, String> {
    if let Some(url) = explicit {
        return normalize_http_base(url);
    }
    if let Ok(guard) = DEFAULTS.read() {
        if let Some(url) = guard.url.as_ref() {
            return Ok(url.clone());
        }
    }
    crate::endpoint::airbus_http_base()
}
