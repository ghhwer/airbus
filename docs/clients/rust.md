# Rust client (`airbus-client`)

Async Tokio SDK for the Airbus JSON-RPC event bus (HTTP + WebSocket).

```bash
cargo add airbus-client
export AIRBUS_URL=http://127.0.0.1:9098
```

Endpoint defaults: `AIRBUS_URL=http(s)://host[:port]`, or `AIRBUS_HOST` /
`AIRBUS_PORT` as `http://host:port` (default `127.0.0.1:9098`).

This SDK talks **plaintext** HTTP/WS (no native TLS). Point it at the daemon or at an
in-cluster / post-termination hop (`http://…`). Edge TLS (Ingress / NGINX) stays outside
the process; do not expect `https://` / `wss://` URLs to negotiate TLS yet.

Push listeners open `GET /rpc/ws`, receive a `session_id`, and pass it to
`attach_listener`. No dial-back / listen host is required.

## Quick start

```rust
use airbus_client::RpcClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = RpcClient::from_env()?;
    assert_eq!(client.ping().await?.as_str(), "pong");

    // Or pin an HTTP endpoint:
    let client = RpcClient::from_url("http://10.0.0.5:9098")?;
    Ok(())
}
```

## Attach and queues: `Queue`

`Queue::connect` / `connect_with` **require a mode** and **ensure** the queue (network
I/O): create if missing, or error if it already exists with a different mode/strategy.
Reuse a connection with `Some(rpc)`.

```rust
use airbus_client::{DispatchStrategy, Queue, QueueMode};
use serde_json::{json, Map};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut q = Queue::connect_with(
        "pipeline_jobs",
        QueueMode::Fifo,
        Some(DispatchStrategy::RoundRobin), // fifo only; None → round_robin
        None,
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
    .await?;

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

`try_attach` returns `Ok(None)` when the queue was deleted under you. `post` returns
`Ok(false)` in the same case. Mode rules: [Queues & Dispatch](../queues-and-dispatch.md).

## Raw RPC: `RpcClient`

Typed methods take generated params from `airbus_client::payloads`:

```rust
use airbus_client::payloads::{
    CreateQueueParams, EventObject, PeekEventsParams, PostEventParams, QueueMode,
};
use airbus_client::RpcClient;
use serde_json::{json, Map};

let rpc = RpcClient::from_env()?;
let queue = "jobs".parse()?;

rpc.create_queue(&CreateQueueParams {
    queue: queue.clone(),
    mode: Some(QueueMode::Broadcast),
    dispatch_strategy: None,
})
.await?;

let mut body = Map::new();
body.insert("hello".into(), json!(true));
let posted = rpc
    .post_event(&PostEventParams {
        queue: queue.clone(),
        event: EventObject(body),
        side: None,
    })
    .await?;
println!("{}", posted.id);

let peeked = rpc
    .peek_events(&PeekEventsParams {
        queue,
        count: 10,
    })
    .await?;
```

Also available: `delete_queue`, `attach_listener`, `detach_listener`, `list_listeners`,
`queue_ready`, `list_queues`, `ping`, `add`, plus `call` / `notify` / `raw`.

Push delivery still goes through `Queue::attach` (reuse the client with
`Queue::connect("jobs", QueueMode::Broadcast, Some(rpc.clone())).await?`). Raw
`attach_listener` registers a WebSocket `session_id` — open `/rpc/ws` yourself if you are
not using `Queue::attach`.

### Batches

```rust
let mut batch = rpc.batch();
let pong = batch.ping()?;
let created = batch.create_queue(&CreateQueueParams {
    queue: "batch-q".parse()?,
    mode: None,
    dispatch_strategy: None,
})?;
batch.send().await?;

assert_eq!(pong.result().await?.as_str(), "pong");
assert!(created.result().await?.created);
```

Enqueue returns `Pending<T>`; read results after `send()`.

## Errors

Failures surface as `ClientError` (`Rpc`, `Protocol`, `Io`, `Other`). RPC errors carry
`RpcError { code, message, .. }` — missing queues / bad params usually `-32602`.

## Local daemon for tests

```rust
use airbus_client::start_server;

let guard = start_server().await?;
assert_eq!(guard.client.ping().await?.as_str(), "pong");
// drops → terminates the child process
```

Requires an `airbus` binary (`AIRBUS_BIN`, default `out/airbus`).

## Crate layout


| Module                             | Role                                                         |
| ---------------------------------- | ------------------------------------------------------------ |
| root re-exports                    | `Queue`, `RpcClient`, modes, `start_server` (`EventListener` from `attach`) |
| `payloads`                         | Generated `*Params` / `*Result`                              |
| `protocol` / `endpoint` / `binary` | Internals                                                    |


Package README: [`client-rs/README.md`](../../client-rs/README.md).
