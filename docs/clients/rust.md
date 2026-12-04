# Rust client (`airbus-client`)

Async Tokio SDK for the Airbus JSON-RPC event bus (HTTP + WebSocket).

```bash
cargo add airbus-client
export AIRBUS_URL=http://127.0.0.1:9098
```

Configure **once**: `AIRBUS_URL=http(s)://…` or `airbus_client::configure(…)`. The SDK
derives both `POST /rpc` and `GET /rpc/ws` from that URI — including WebSocket session
setup. You never pass a `session_id`.

This SDK talks **plaintext** HTTP/WS (no native TLS). Point it at the daemon or at an
in-cluster / post-termination hop (`http://…`). Edge TLS (Ingress / NGINX) stays outside
the process; do not expect `https://` / `wss://` URLs to negotiate TLS yet.

## Quick start

```rust
use airbus_client::{configure, Client};
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    configure(Some("http://10.0.0.5:9098"), Some(Duration::from_secs(2)))?;
    let client = Client::from_env()?;
    assert_eq!(client.ping().await?.as_str(), "pong");

    // Or pin without configure:
    let client = Client::from_url("http://10.0.0.5:9098")?;
    Ok(())
}
```

## Queues: `Queue`

`Queue::connect` / `connect_with` **require a mode** and **ensure** the queue (network
I/O): create if missing, or error if it already exists with a different mode/strategy.
Reuse a connection with `Some(client)`.

```rust
use airbus_client::{Client, DispatchStrategy, Queue, QueueMode};
use serde_json::{json, Map};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::from_env()?;
    let mut q = Queue::connect_with(
        "pipeline_jobs",
        QueueMode::Fifo,
        Some(DispatchStrategy::RoundRobin), // fifo only; None → round_robin
        Some(client),
    )
    .await?;

    q.attach(
        |event| async move {
            println!("{event}");
            Ok(())
        },
        Some(100), // max_events
        None,      // exhaustion_timeout_ms
        None,      // max_retries
    )
    .await?; // SDK opens /rpc/ws and attaches

    let mut event = Map::new();
    event.insert("type".into(), json!("job"));
    event.insert("n".into(), json!(1));
    assert!(q.post(event).await?);
    assert!(q.is_ready().await?);

    q.close().await;
    Ok(())
}
```

### Full-duplex (`a` ↔ `b`)

Sides are neutral labels — your application decides what each means.

```rust
use airbus_client::{DuplexSide, Queue, QueueMode};
use serde_json::{json, Map};

let mut side_a = Queue::connect("link", QueueMode::FullDuplex, None)
    .await?
    .with_side(DuplexSide::A);
let mut side_b = Queue::connect("link", QueueMode::FullDuplex, None)
    .await?
    .with_side(DuplexSide::B);

side_a.attach(|e| async move { println!("a {e}"); Ok(()) }, Some(100), None, None)
    .await?;
side_b
    .attach(|e| async move { println!("b {e}"); Ok(()) }, Some(100), None, None)
    .await?;

let mut from_a = Map::new();
from_a.insert("from".into(), json!("a"));
side_a.post(from_a).await?;
```

`try_attach` / `post` return `None` / `false` when the queue was deleted under you.
See [Queues & Dispatch](../queues-and-dispatch.md) for mode rules.

## Admin helpers on `Client`

Typed methods for peek/list/create without a `Queue` handle. Params/results live in
`airbus_client::payloads`.

```rust
use airbus_client::payloads::{CreateQueueParams, PeekEventsParams, PostEventParams};
use airbus_client::{Client, QueueMode};
use serde_json::{json, Map};

let client = Client::from_env()?;
client
    .create_queue(&CreateQueueParams {
        queue: "jobs".parse()?,
        mode: Some(QueueMode::Broadcast),
        dispatch_strategy: None,
    })
    .await?;

let mut event = Map::new();
event.insert("hello".into(), json!(true));
let posted = client
    .post_event(&PostEventParams {
        queue: "jobs".parse()?,
        event: event.into(),
        side: None,
    })
    .await?;
println!("{}", &*posted.id);

let peeked = client
    .peek_events(&PeekEventsParams {
        queue: "jobs".parse()?,
        count: 10,
    })
    .await?;
```

Push delivery is **only** via `Queue::attach` — the SDK holds the WebSocket session.

## Errors

Failures surface as `ClientError` (often wrapping `RpcError`). Invalid params / missing
queues typically use JSON-RPC code `-32602`.

## Local daemon for tests

```rust
use airbus_client::start_server;

#[tokio::test]
async fn smoke() {
    let guard = start_server().await.unwrap();
    assert_eq!(guard.client.ping().await.unwrap().as_str(), "pong");
}
```

Requires an `airbus` binary (`AIRBUS_BIN`, default `out/airbus`).

## Crate layout

| Item | Role |
| ---- | ---- |
| `Client`, `Queue`, `configure` | Public app API |
| `payloads` | Generated `*Params` / `*Result` |
| `rpc` / `endpoint` / `protocol` | SDK internals (not app API) |

Package README: [`client-rs/README.md`](../../client-rs/README.md).
