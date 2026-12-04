# Airbus clients

Language SDKs for the Airbus JSON-RPC event bus over HTTP `POST /rpc` + WebSocket
`GET /rpc/ws` on `:9098`. The daemon is distributed separately — install a client, point it at
a running Airbus, then publish and listen.


| Client             | Package                     | Docs                   |
| ------------------ | --------------------------- | ---------------------- |
| Python             | `airbus-client` (PyPI)      | [python.md](python.md) |
| Rust (async Tokio) | `airbus-client` (crates.io) | [rust.md](rust.md)     |


## Shared concepts

- **Endpoint**: `AIRBUS_URL=http(s)://host[:port]` (default `http://127.0.0.1:9098`).
- **Queue handle**: thin `Queue` / typed RPC wrappers for create, post, attach, readiness.
- **Raw RPC**: typed `*Params` / `*Result` for every OpenRPC method.
- **Push delivery**: clients open `GET /rpc/ws`, receive a `session_id`, then `attach_listener`;
  the daemon pushes `on_event` on that session (no dial-back).

Queue modes and dispatch rules: [Queues & Dispatch](../queues-and-dispatch.md).
Framing / codegen: [Protocol](../protocol.md). Methods & payloads: [`schema/openrpc.json`](../../schema/openrpc.json).

## Run the daemon first

```bash
docker run --rm -p 9098:9098 ghcr.io/ghhwer/airbus:latest
# AIRBUS_URL=http://127.0.0.1:9098 — UI + /rpc + /rpc/ws
```

Kubernetes / Ingress: expose the HTTP port only; terminate TLS at the edge (NGINX /
Ingress / similar) so external clients use `https` / `wss`, then forward plaintext to the
daemon. Enable WebSocket upgrade on the Ingress (standard for most controllers).

- **Python** SDK: `https` RPC and `wss` push work via stdlib TLS when pointed at that edge.
- **Rust** SDK: plaintext TCP only today — prefer in-cluster / post-termination
  `http://…` / `ws://…` (or a local sidecar). `https://` URL parsing is accepted for
  symmetry with env docs, but the client does not wrap TLS yet.

From this repo (contributors): see [CONTRIBUTING.md](../../CONTRIBUTING.md).
