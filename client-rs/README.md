# airbus-client

Async Tokio SDK for the [Airbus](https://github.com/ghhwer/airbus) JSON-RPC event bus.

```bash
cargo add airbus-client
```

```rust
use airbus_client::RpcClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = RpcClient::from_env()?;
    assert_eq!(client.ping().await?.as_str(), "pong");
    Ok(())
}
```

Endpoint defaults: `AIRBUS_URL=http://host:9098`. Push uses WebSocket `/rpc/ws`
(no dial-back). Plaintext HTTP/WS only — point at the daemon or a post-TLS hop;
native `https`/`wss` is not implemented yet.

The daemon is distributed separately (container image or `cargo`/`make build`).
See the [repository README](https://github.com/ghhwer/airbus) for run instructions and
[docs/clients/rust.md](../docs/clients/rust.md) for usage (Queue, listen, batch).
