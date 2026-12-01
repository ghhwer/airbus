# Airbus Overview

## Components

- **Daemon** (`src/`): JSON-RPC event bus (HTTP `/rpc` + WebSocket `/ws`; legacy TCP).
- **Python / Rust / embedded clients**: published SDKs (PyPI, crates.io, Release zip).
- **Debug UI** (`resources/ui/`): inspect queues and run RPC in the browser.
- **Container**: [`ghcr.io/ghhwer/airbus`](https://github.com/ghhwer/airbus/pkgs/container/airbus).

```
┌─────────────────────────────────────────────────────────────────┐
│                         Your application                        │
│                                                                 │
│   airbus-client (pip / crates.io / ESP32)                       │
│     ── HTTP POST /rpc + WS /ws (:9098) ──▶ Airbus daemon        │
└─────────────────────────────────────────────────────────────────┘
```

## Capabilities

1. Named queues with three modes ([Queues & Dispatch](queues-and-dispatch.md)):
  - `broadcast` — every listener gets every event
  - `fifo` — one listener per event; optional `round_robin` / `single_node`
  - `full-duplex` — host ↔ device cross-route (`side` required)
2. UUIDv7 event IDs (time-ordered)
3. Push `on_event` delivery over WebSocket with acks, retries, timeouts
4. Non-destructive `peek_events`
5. Schema-first OpenRPC / JSON Schema; generated client types
6. HTTP UI + `POST /rpc` + `GET /ws` (primary); legacy TCP `:9097` for lab RPC

## Quick start (consume)

```bash
docker run --rm -p 9097:9097 -p 9098:9098 ghcr.io/ghhwer/airbus:latest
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
| `AIRBUS_URL`                  | (unset → TCP localhost)     | Prefer `http(s)://host:9098`                 |
| `AIRBUS_HOST` / `AIRBUS_PORT` | `127.0.0.1` / `9097`        | Legacy TCP fallbacks                         |
| `AIRBUS_BIN`                  | `out/airbus`                | Binary for tests / helpers (dev)             |


## More docs

- [Client usage](clients/README.md) — [Python](clients/python.md) · [Rust](clients/rust.md) · [Embedded](clients/embedded.md)
- [Queues & Dispatch](queues-and-dispatch.md)
- [Protocol](protocol.md) · [Architecture](architecture.md)
- [AI agents (adopters)](agents/README.md)
- [CONTRIBUTING.md](../CONTRIBUTING.md) — develop and change this tree
