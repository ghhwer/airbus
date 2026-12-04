# airbus-client

Async Tokio SDK for the [Airbus](https://github.com/ghhwer/airbus) JSON-RPC event bus.

```bash
cargo add airbus-client
```

```rust
use airbus_client::{Client, Queue, QueueMode};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::from_env()?; // prefer AIRBUS_URL=http://127.0.0.1:9098
    assert_eq!(client.ping().await?.as_str(), "pong");

    let mut q = Queue::connect("jobs", QueueMode::Fifo, Some(client)).await?;
    q.attach(|e| async move { println!("{e}"); Ok(()) }, None, None, None)
        .await?;
    Ok(())
}
```

Endpoint: `AIRBUS_URL=http://host:9098` or `configure(…)`. One base covers
`POST /rpc` and WebSocket push (`/rpc/ws`); the SDK owns session setup.
Plaintext HTTP/WS only — point at the daemon or a post-TLS hop; native `https`/`wss`
is not implemented yet.

The daemon is distributed separately (container image or `cargo`/`make build`).
See the [repository README](https://github.com/ghhwer/airbus) for run instructions and
[docs/clients/rust.md](../docs/clients/rust.md) for usage.
