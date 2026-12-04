use airbus_client::endpoint::{
    airbus_http_base, http_base_to_ws_url, normalize_http_base, tcp_peer_from_http_base,
};
use airbus_client::{configure, reset_configure, Client};
use std::sync::Mutex;
use std::time::Duration;

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn airbus_endpoint_defaults() {
    let _guard = ENV_LOCK.lock().unwrap();
    reset_configure();
    std::env::remove_var("AIRBUS_URL");
    assert_eq!(airbus_http_base().unwrap(), "http://127.0.0.1:9098");
}

#[test]
fn airbus_endpoint_rejects_tcp_url() {
    let _guard = ENV_LOCK.lock().unwrap();
    reset_configure();
    std::env::set_var("AIRBUS_URL", "10.0.0.2:19097");
    assert!(airbus_http_base().is_err());
    std::env::remove_var("AIRBUS_URL");
}

#[test]
fn airbus_endpoint_from_http_url() {
    let _guard = ENV_LOCK.lock().unwrap();
    reset_configure();
    std::env::set_var("AIRBUS_URL", "http://10.0.0.2:9098/rpc");
    assert_eq!(airbus_http_base().unwrap(), "http://10.0.0.2:9098");
    std::env::remove_var("AIRBUS_URL");
}

#[test]
fn client_from_http_url() {
    let _guard = ENV_LOCK.lock().unwrap();
    reset_configure();
    let client = Client::from_url("https://queue.example/rpc").unwrap();
    assert_eq!(client.http_base(), Some("https://queue.example"));
}

#[test]
fn client_rejects_tcp_url() {
    assert!(Client::from_url("10.1.2.3:4040").is_err());
}

#[test]
fn configure_overrides_env() {
    let _guard = ENV_LOCK.lock().unwrap();
    reset_configure();
    std::env::set_var("AIRBUS_URL", "http://127.0.0.1:9099");
    configure(Some("http://10.0.0.5:9098"), Some(Duration::from_secs(4))).unwrap();
    let client = Client::from_env().unwrap();
    assert_eq!(client.http_base(), Some("http://10.0.0.5:9098"));
    let explicit = Client::from_url("http://127.0.0.1:1").unwrap();
    assert_eq!(explicit.http_base(), Some("http://127.0.0.1:1"));
    reset_configure();
    std::env::remove_var("AIRBUS_URL");
}

#[test]
fn normalize_and_ws_helpers() {
    assert_eq!(
        normalize_http_base("http://127.0.0.1:9098/rpc").unwrap(),
        "http://127.0.0.1:9098"
    );
    assert_eq!(
        http_base_to_ws_url("http://127.0.0.1:9098").unwrap(),
        "ws://127.0.0.1:9098/rpc/ws"
    );
    assert_eq!(
        http_base_to_ws_url("https://queue.example").unwrap(),
        "wss://queue.example/rpc/ws"
    );
    assert_eq!(
        tcp_peer_from_http_base("https://queue.example").unwrap(),
        ("queue.example".to_string(), 443)
    );
    assert_eq!(
        tcp_peer_from_http_base("http://10.0.0.2:9098").unwrap(),
        ("10.0.0.2".to_string(), 9098)
    );
}
