# Airbus Overview

## Components

- **Daemon** (`src/`): JSON-RPC event bus (HTTP `/rpc` + WebSocket `/rpc/ws`).
- **Python / Rust clients**: published SDKs (PyPI, crates.io).
- **Debug UI** (`resources/ui/`): inspect queues and run RPC in the browser.
- **Container**: [`ghcr.io/ghhwer/airbus`](https://github.com/ghhwer/airbus/pkgs/container/airbus).

```
┌─────────────────────────────────────────────────────────────────┐
│                         Your application                        │
│                                                                 │
│   airbus-client (pip / crates.io)                               │
│     ── HTTP POST /rpc + WS /rpc/ws (:9098) ──▶ Airbus daemon    │
└─────────────────────────────────────────────────────────────────┘
```

## Capabilities

1. Named queues with three modes ([Queues & Dispatch](queues-and-dispatch.md)):
  - `broadcast` — every listener gets every event
  - `fifo` — one listener per event; optional `round_robin` / `single_node`
  - `full-duplex` — two-sided cross-route (`side` `a`/`b`; app-defined meaning)
2. UUIDv7 event IDs (time-ordered)
3. Push `on_event` delivery over WebSocket with acks, retries, timeouts
4. Non-destructive `peek_events`
5. Schema-first OpenRPC / JSON Schema; generated client types
6. HTTP UI + `POST /rpc` + `GET /rpc/ws` on `:9098`

## Quick start (consume)

```bash
docker run --rm -p 9098:9098 ghcr.io/ghhwer/airbus:latest
export AIRBUS_URL=http://127.0.0.1:9098
```

```bash
pip install airbus-client
```

```python
from airbus_client import Queue, QueueMode

q = Queue("jobs", mode=QueueMode.fifo)
q.attach(lambda e: print(e["event"]))
q.post({"type": "hello"})
```

Build/run from this repo: [CONTRIBUTING.md](../CONTRIBUTING.md).

## Environment


| Variable                      | Default                     | Purpose                                      |
| ----------------------------- | --------------------------- | -------------------------------------------- |
| `AIRBUS_URL`                  | `http://127.0.0.1:9098`     | Client HTTP base                             |
| `AIRBUS_HOST` / `AIRBUS_PORT` | `127.0.0.1` / `9098`        | Fallback when `AIRBUS_URL` unset             |
| `AIRBUS_BIN`                  | `out/airbus`                | Binary for tests / helpers (dev)             |
| `AIRBUS_MAX_RPC_BODY_BYTES`   | `1048576` (1 MiB)           | Daemon cap for `POST /rpc` request bodies    |


## More docs

- [Client usage](clients/README.md) — [Python](clients/python.md) · [Rust](clients/rust.md)
- [Queues & Dispatch](queues-and-dispatch.md)
- [Protocol](protocol.md) · [Architecture](architecture.md)
- [AI agents (adopters)](agents/README.md)
- [CONTRIBUTING.md](../CONTRIBUTING.md) — develop and change this tree
