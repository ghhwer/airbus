use airbus_client::endpoint::{
    airbus_http_base, http_base_to_ws_url, normalize_http_base, tcp_peer_from_http_base,
};
use airbus_client::RpcClient;
use std::sync::Mutex;

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn airbus_endpoint_defaults() {
    let _guard = ENV_LOCK.lock().unwrap();
    std::env::remove_var("AIRBUS_URL");
    std::env::remove_var("AIRBUS_HOST");
    std::env::remove_var("AIRBUS_PORT");
    assert_eq!(
        airbus_http_base().unwrap(),
        "http://127.0.0.1:9098"
    );
}

#[test]
fn airbus_endpoint_rejects_tcp_url() {
    let _guard = ENV_LOCK.lock().unwrap();
    std::env::set_var("AIRBUS_URL", "10.0.0.2:19097");
    assert!(airbus_http_base().is_err());
    std::env::remove_var("AIRBUS_URL");
}

#[test]
fn airbus_endpoint_from_http_url() {
    let _guard = ENV_LOCK.lock().unwrap();
    std::env::set_var("AIRBUS_URL", "http://10.0.0.2:9098/rpc");
    assert_eq!(
        airbus_http_base().unwrap(),
        "http://10.0.0.2:9098"
    );
    std::env::remove_var("AIRBUS_URL");
}

#[test]
fn rpc_client_from_http_url() {
    let client = RpcClient::from_url("https://queue.example/rpc").unwrap();
    assert_eq!(client.http_base.as_deref(), Some("https://queue.example"));
    assert_eq!(client.ws_url().unwrap(), "wss://queue.example/rpc/ws");
}

#[test]
fn rpc_client_rejects_tcp_url() {
    assert!(RpcClient::from_url("10.1.2.3:4040").is_err());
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
        tcp_peer_from_http_base("http://10.0.0.2:9098").unwrap(),
        ("10.0.0.2".to_string(), 9098)
    );
}
