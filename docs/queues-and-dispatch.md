# Airbus Queues & Event Dispatch

This document explains the queuing semantics, dispatch algorithms, listener lifecycle, and
delivery reliability mechanisms in Airbus. Method shapes: `[schema/openrpc.json](../schema/openrpc.json)` and `[schema/payloads/](../schema/payloads/)`. Framing/codegen: [Protocol](protocol.md).

## Queue Lifecycle & Configuration

Queues in Airbus are named in-memory channels configured with specific delivery semantics.

### Ensuring a Queue (python example)

Prefer the thin `Queue` handle: **constructing it requires `mode` and ensures** the
queue (create if missing; error if it exists with a different mode/strategy). That is
a network round-trip. Raw `RpcClient` + params remain available for advanced use:

```python
from airbus_client import Queue, QueueMode, DispatchStrategy

q = Queue(
    "pipeline_jobs",  # AIRBUS_URL=http://…:9098
    mode=QueueMode.fifo,
    dispatch_strategy=DispatchStrategy.round_robin,
)
```

Equivalent raw RPC:

```python
from airbus_client import RpcClient
from airbus_client.payloads import CreateQueueParams, QueueMode, DispatchStrategy

client = RpcClient()  # same env defaults
client.create_queue(
    CreateQueueParams(
        queue="pipeline_jobs",
        mode=QueueMode.fifo,
        dispatch_strategy=DispatchStrategy.round_robin,
    )
)
```

### Queue modes vs dispatch strategy

These are **two different knobs**. Do not confuse them:


| Concept               | Wire field          | What it controls                                                                                 |
| --------------------- | ------------------- | ------------------------------------------------------------------------------------------------ |
| **Queue mode**        | `mode`              | How events are routed (fan-out, competing consumer, or two-sided cross-route). Set once at `create_queue`. |
| **Dispatch strategy** | `dispatch_strategy` | How a **fifo** queue picks among multiple listeners. **Fifo only.**                              |


`create_queue` **rejects** `dispatch_strategy` when `mode` is `broadcast` or `full-duplex` (including when `mode` is omitted and defaults to `broadcast`). Error: `dispatch_strategy is only valid when mode is fifo`. Omitting the field is fine (fifo defaults to `round_robin`). If the queue **already exists** with a different mode or strategy, `create_queue` errors instead of silently no-oping. Params: `[create_queue_params.schema.json](../schema/payloads/create_queue_params.schema.json)`. `list_queues` exposes both `mode` and `dispatch_strategy` on each `QueueInfo`.

### Queue Modes

Airbus supports **three** modes (`broadcast`, `fifo`, `full-duplex`):

```
Broadcast (fan-out)                      FIFO (competing consumers)
───────────────────                      ──────────────────────────

       ┌───────────────┐                        ┌───────────────┐
       │ Queue (Event) │                        │ Queue (Event) │
       └───┬───┬───┬───┘                        └───────┬───────┘
           │   │   │                                    │ round_robin / single_node
   ┌───────┘   │   └───────┐                            │
   ▼           ▼           ▼                            ▼
Listener 1  Listener 2  Listener 3                  one listener
(all receive)                                       (per event)

Full-duplex (cross-route)
─────────────────────────
  side `a` listener  <──events──>  side `b` listener
  (exactly one per side; `side` required on attach/post;
   apps decide what `a`/`b` mean)
```



#### 1. `broadcast`

- **Semantics**: Every attached listener receives every event.
- **Listeners**: Many allowed.
- `dispatch_strategy`: Must not be set.
- **Use cases**: Notifications, cache invalidation, SSE / telemetry fan-out.

#### 2. `fifo`

- **Semantics**: Each event goes to **exactly one** listener (competing consumers).
- `dispatch_strategy` (optional; default `round_robin`):
  - `round_robin` — cycle through healthy listeners; many may attach.
  - `single_node` — **at most one** listener may attach; a second `attach_listener` from a **different WebSocket `session_id`** fails with `fifo single_node queue already has a listener`. Reattaching with the **same `session_id`** replaces the prior registration (crash recovery).
- **Use cases**: Job workers, exclusive single consumer pipelines.

#### 3. `full-duplex`

- **Semantics**: Exactly one `a` and one `b` listener; each event is delivered only to the **opposite** side of the publisher.
- `side`: Required on `attach_listener` / `post_event` (`a` or `b`); rejected on other modes. Labels are neutral — the application decides what each side means.
- `dispatch_strategy`: Must not be set. Exclusivity is always one listener per side (not controlled by strategy). Reattaching with the same `session_id` on a side replaces the stale registration.
- **Use cases**: Any two-party bus (controller↔agent, service↔service, etc.).

### Queue readiness (`queue_ready`)

Mode-aware readiness is decided by the engine (not re-implemented in clients):


| Mode                 | `ready` when                                                 |
| -------------------- | ------------------------------------------------------------ |
| `fifo` / `broadcast` | Queue exists                                                 |
| `full-duplex`        | Queue exists and both `a` and `b` listeners are attached |


Missing queues return `{ ready: false }` (not an error). Preferred client API: `Queue.is_ready()`. Result shape: `[queue_ready_result.schema.json](../schema/payloads/queue_ready_result.schema.json)`.

### Deleting a queue

`delete_queue` removes the named queue from the registry (buffered events and attached listeners go with it). Missing queues return `{ deleted: false }` (idempotent, not an error). Preferred client API: `Queue.delete()`.

---

## Event Ingestion & UUIDv7 Identification

When a client calls `post_event`:

1. **Validation**: The queue existence and event JSON structure are validated against `post_event_params.schema.json`.
2. **UUIDv7 Generation**: Airbus generates a monotonically increasing, time-sortable **UUIDv7** (RFC 9562) identifier:
  - 48-bit UNIX millisecond timestamp ensures chronological ordering.
  - 74 bits of pseudo-random data guarantee collision resistance.
  - Formatted as standard 36-character hyphenated UUID (e.g. `0191eb73-8a39-7f41-a6cd-2895b6c3109a`).
3. **Queue Storage**: The event is placed into the queue's internal buffer.
4. **Immediate Ack**: The publisher receives a `PostEventResult` containing `{ id, queue }`. The publisher is unblocked immediately; event dispatch occurs asynchronously in the background.

---

## Listener Architecture & Callbacks

Airbus uses **client-initiated WebSocket push**: listeners open `GET /rpc/ws`, receive a
`session_id`, then call `attach_listener`. The daemon pushes JSON-RPC `on_event` on that
session (no dial-back).

### 1. Attaching a Listener

Prefer the thin `Queue` handle (opens `/rpc/ws` and attaches for you). Raw attach:

```python
from airbus_client.payloads import AttachListenerParams

# session_id comes from the WebSocket hello frame after GET /rpc/ws
res = client.attach_listener(
    AttachListenerParams(
        queue="pipeline_jobs",
        session_id=session_id,
        max_retries=5,
        exhaustion_timeout_ms=15000,
    )
)
listener_id = res.listener_id
```

### 2. The `on_event` Callback

When an event is ready for dispatch, a dispatcher worker sends JSON-RPC `on_event` as a
WebSocket text frame with `{ queue, id, event }`. The listener must acknowledge with
`{ "status": "ok" }`. Shapes: [`listener_event_params.schema.json`](../schema/payloads/listener_event_params.schema.json),
[`listener_event_result.schema.json`](../schema/payloads/listener_event_result.schema.json)
(`status` enum is `"ok"` only).

Failures are transport, timeout, or decode errors — not an application-level reject status.

### 3. Detaching a Listener

When a worker shuts down, it detaches (and closes the WebSocket) to avoid further callbacks:

```python
from airbus_client.payloads import DetachListenerParams

client.detach_listener(DetachListenerParams(listener_id=listener_id))
```

---

## Retries, Deadlines & Fault Tolerance

Airbus manages delivery failures automatically based on per-listener configuration:


| Parameter               | Default       | Meaning                                                        |
| ----------------------- | ------------- | -------------------------------------------------------------- |
| `max_retries`           | `3`           | Maximum number of delivery attempts before exhausting delivery |
| `exhaustion_timeout_ms` | `10000` (10s) | Maximum total time window allowed for event acknowledgment     |


### Failure Handling Flow

1. If the WebSocket session is gone, the write times out, or the response cannot be
   decoded as a valid `status: "ok"` ack, the attempt fails.
2. Upon failure:
  - In `broadcast` mode: The dispatcher records the failure and schedules a retry for that specific listener if `attempt < max_retries`.
  - In `fifo` mode: The event is immediately requeued and dispatched to another available listener.
3. If an event exceeds its `exhaustion_timeout_ms` or `max_retries`, it is marked exhausted.
4. If a listener process reconnects and calls `attach_listener` again before exhaustion
   eviction, Airbus **replaces** the stale registration when the new attach uses the
   **same `session_id`**. A different session still fails exclusivity checks for
   `fifo`/`single_node` and `full-duplex` sides. `broadcast` / `fifo`/`round_robin` keep
   allowing multiple listeners (each with its own session).

---

## Non-Destructive Event Peeking

Clients and monitoring tools can inspect queued events without consuming them using `peek_events`:

```python
from airbus_client.payloads import PeekEventsParams

peek = client.peek_events(PeekEventsParams(queue="pipeline_jobs", count=5))
for item in peek.events:
    print(f"Event {item.id}: {item.event}")
```

The debug UI uses the same call to show live queue state without disrupting active consumers.

---

## Python Integration Example

Prefer the thin `Queue` handle (opens `/rpc/ws`, attaches with `session_id`, handles acks):

```python
from airbus_client import Queue, QueueMode

def run_worker():
    with Queue("tasks", mode=QueueMode.fifo) as q:
        q.attach(lambda e: print(e["event"]))
        # keep process alive while the WebSocket session runs
        import time
        while True:
            time.sleep(1)
```

