# Python client (`airbus-client`)

Install from PyPI and talk to a running Airbus daemon over HTTP + WebSocket.

```bash
pip install airbus-client
export AIRBUS_URL=http://127.0.0.1:9098
```

Endpoint defaults: `AIRBUS_URL=http://host:9098`, or `AIRBUS_HOST` /
`AIRBUS_PORT` as `http://host:port` (default `127.0.0.1:9098`).

`https://` and `wss://` work via stdlib TLS when the URL points at a TLS-terminating edge
(Ingress / NGINX). The daemon itself remains plain HTTP/WS.

Push listeners open `GET /rpc/ws`, receive a `session_id`, and pass it to
`attach_listener`. No dial-back / listen host is required.

## Quick start

```python
from airbus_client import RpcClient

client = RpcClient()  # env defaults (prefer AIRBUS_URL=http://…)
assert client.ping() == "pong"

# Or pin an HTTP endpoint:
client = RpcClient.from_url("http://10.0.0.5:9098")
```

## Attach and queues: `Queue`

`Queue(...)` **requires `mode`** and **ensures** the queue on construct (network I/O):
creates it if missing, or raises if it already exists with a different mode/strategy.
Reuse a connection with `client=`.

```python
from airbus_client import DispatchStrategy, Queue, QueueMode

q = Queue(
    "pipeline_jobs",
    mode=QueueMode.fifo,
    dispatch_strategy=DispatchStrategy.round_robin,  # fifo only; omit → round_robin
)

def on_event(event: dict) -> None:
    # event shape: {"id": "...", "queue": "...", "event": {...}}
    print(event["event"])

listener = q.attach(on_event)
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

## Raw RPC: `RpcClient`

Typed methods mirror the OpenRPC catalog. Params/results live in `airbus_client.payloads`.

```python
from airbus_client import RpcClient, QueueMode
from airbus_client.payloads import (
    CreateQueueParams,
    PeekEventsParams,
    PostEventParams,
)

client = RpcClient()
client.create_queue(CreateQueueParams(queue="jobs", mode=QueueMode.broadcast))
posted = client.post_event(PostEventParams(queue="jobs", event={"hello": True}))
print(posted.id)  # UUIDv7

peeked = client.peek_events(PeekEventsParams(queue="jobs", count=10))
for item in peeked.events:
    print(item.id, item.event)

print(client.list_queues().queues)
```

Other methods: `delete_queue`, `attach_listener`, `detach_listener`, `list_listeners`,
`queue_ready`, plus `ping` / `add` for smoke tests. Escape hatch: `call` / `notify`.

Push delivery still goes through `Queue.attach` (reuse the client with
`Queue("jobs", mode=..., client=client)`). Raw `attach_listener` registers a WebSocket
`session_id` — open `/rpc/ws` yourself if you are not using `Queue.attach`.

### Batches

Calls inside `with client.batch()` are deferred into one JSON-RPC batch document. Typed
methods return a `Pending` until the block exits successfully:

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

with start_server() as rpc:
    assert rpc.ping() == "pong"
```

Requires an `airbus` binary on `AIRBUS_BIN` (default `out/airbus` after `make build`).

## Package layout

| Import | Role |
| ------ | ---- |
| `airbus_client` | Public: `Queue`, `RpcClient`, modes, `start_server` (`EventListener` from `attach`) |
| `airbus_client.payloads` | Generated `*Params` / `*Result` |
| `protocol` / `binary` / `endpoint` / `ws` | Internals |

Package README: [`client-py/README.md`](../../client-py/README.md).
