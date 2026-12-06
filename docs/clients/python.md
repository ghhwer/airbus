# Python client (`airbus-client`)

Install from PyPI and talk to a running Airbus daemon over HTTP + WebSocket.

```bash
pip install airbus-client
export AIRBUS_URL=http://127.0.0.1:9098
```

Configure **once**: `AIRBUS_URL=http(s)://…` or `configure(url=…)`. The SDK derives
both `POST /rpc` and `GET /rpc/ws` from that URI — including WebSocket session setup.
You never pass a `session_id`.

`https://` / `wss://` work via stdlib TLS when pointed at a TLS-terminating edge
(Ingress / NGINX). The daemon itself remains plain HTTP/WS.

## Quick start

```python
from airbus_client import Client, configure

configure(url="http://10.0.0.5:9098")  # optional if AIRBUS_URL is set
client = Client()
assert client.ping() == "pong"

# Or pin without configure:
client = Client.from_url("http://10.0.0.5:9098")
```

## Queues: `Queue`

`Queue(...)` **requires `mode`** and **ensures** the queue on construct (network I/O):
creates it if missing, or raises if it already exists with a different mode/strategy.
Reuse a connection with `client=`.

```python
from airbus_client import Client, DispatchStrategy, Queue, QueueMode

client = Client()  # or omit and rely on AIRBUS_URL / configure()

q = Queue(
    "pipeline_jobs",
    mode=QueueMode.fifo,
    client=client,
    dispatch_strategy=DispatchStrategy.round_robin,  # fifo only; omit → round_robin
)

def on_event(event: dict) -> None:
    # event shape: {"id": "...", "queue": "...", "event": {...}}
    print(event["event"])

listener = q.attach(on_event)  # SDK opens /rpc/ws and attaches
assert q.post({"type": "job", "n": 1})
assert q.is_ready()

q.close()  # detach + close WebSocket
# or: with Queue("pipeline_jobs", mode=QueueMode.fifo) as q: ...
```

### Full-duplex (`a` ↔ `b`)

Sides are neutral labels — your application decides what each means.

```python
from airbus_client import DuplexSide, Queue, QueueMode

side_a = Queue("link", mode=QueueMode.full_duplex, side=DuplexSide.a)
side_b = Queue("link", mode=QueueMode.full_duplex, side=DuplexSide.b)

side_a.attach(lambda e: print("a got", e["event"]))
side_b.attach(lambda e: print("b got", e["event"]))

side_a.post({"from": "a"})  # → b
side_b.post({"from": "b"})  # → a
```

`try_attach` / `post` return `None` / `False` when the queue was deleted under you.
See [Queues & Dispatch](../queues-and-dispatch.md) for mode rules.

## Admin helpers on `Client`

Typed methods for peek/list/create without a `Queue` handle. Params/results live in
`airbus_client.payloads`.

```python
from airbus_client import Client, QueueMode
from airbus_client.payloads import CreateQueueParams, PeekEventsParams, PostEventParams

client = Client()
client.create_queue(CreateQueueParams(queue="jobs", mode=QueueMode.broadcast))
posted = client.post_event(PostEventParams(queue="jobs", event={"hello": True}))
print(posted.id)  # UUIDv7

peeked = client.peek_events(PeekEventsParams(queue="jobs", count=10))
for item in peeked.events:
    print(item.id, item.event)

print(client.list_queues().queues)
```

Other methods: `delete_queue`, `list_listeners`, `queue_ready`, plus `ping` / `add`.
Push delivery is **only** via `Queue.attach` — the SDK holds the WebSocket session.

### Batches

```python
with client.batch():
    pong = client.ping()
    created = client.create_queue(CreateQueueParams(queue="batch-q"))
    posted = client.post_event(PostEventParams(queue="batch-q", event={"n": 1}))

assert pong.result == "pong"
assert created.result.created
assert posted.result.id
```

Nested batches are not supported.

## Errors

RPC failures raise `RpcError` (`code`, `message`, optional `data`). Invalid params and
missing queues typically use code `-32602`.

## Local daemon for tests

```python
from airbus_client import start_server

with start_server() as client:
    assert client.ping() == "pong"
```

Requires an `airbus` binary on `AIRBUS_BIN` (default `out/airbus` after `make build`).

## Package layout

| Import | Role |
| ------ | ---- |
| `airbus_client` | Public: `Client`, `Queue`, `configure`, modes, `start_server` |
| `airbus_client.payloads` | Generated `*Params` / `*Result` |
| `airbus_client.methods` | Generated OpenRPC stubs (mixed into internal `RpcClient`) |
| `rpc` / `protocol` / `endpoint` / `ws` | SDK internals (not app API) |

Package README: [`client-py/README.md`](../../client-py/README.md).
