# Airbus clients

Language SDKs for the Airbus JSON-RPC event bus. Prefer HTTP `POST /rpc` + WebSocket
`GET /ws` on `:9098`. Legacy TCP `:9097` remains for lab RPC only (no push). The daemon is
distributed separately — install a client, point it at a running Airbus, then publish and
listen.


| Client             | Package                     | Docs                       |
| ------------------ | --------------------------- | -------------------------- |
| Python             | `airbus-client` (PyPI)      | [python.md](python.md)     |
| Rust (async Tokio) | `airbus-client` (crates.io) | [rust.md](rust.md)         |
| Arduino / ESP32    | GitHub Release zip          | [embedded.md](embedded.md) |


## Shared concepts

- **Endpoint**: `AIRBUS_URL=http(s)://host[:port]` (primary), or legacy `host:port` TCP.
- **Queue handle**: thin `Queue` / typed RPC wrappers for create, post, attach, readiness.
- **Raw RPC**: typed `*Params` / `*Result` (or ArduinoJson structs) for every OpenRPC method.
- **Push delivery**: clients open `GET /ws`, receive a `session_id`, then `attach_listener`;
  the daemon pushes `on_event` on that session (no dial-back).

Queue modes and dispatch rules: [Queues & Dispatch](../queues-and-dispatch.md).
Framing / codegen: [Protocol](../protocol.md). Methods & payloads: [`schema/openrpc.json`](../../schema/openrpc.json).

## Run the daemon first

```bash
docker run --rm -p 9097:9097 -p 9098:9098 ghcr.io/ghhwer/airbus:latest
# Prefer AIRBUS_URL=http://127.0.0.1:9098 — UI + /rpc + /ws
# Legacy TCP JSON-RPC still on :9097 (lab only)
```

Kubernetes / Ingress: expose the HTTP port only; terminate TLS so clients use `https` /
`wss`. Enable WebSocket upgrade on the Ingress (standard for most controllers).

From this repo (contributors): see [CONTRIBUTING.md](../../CONTRIBUTING.md).
