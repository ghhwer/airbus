# Airbus Protocol & Contracts

Airbus speaks [JSON-RPC 2.0](https://www.jsonrpc.org/specification) — request/response
envelopes, `result` vs `error`, and standard error codes are defined there, not here.

This doc covers what Airbus adds on top: transport framing, schema as SOT, codegen, and
where envelope handling is allowed to live. Method names and payload shapes:
[`schema/openrpc.json`](../schema/openrpc.json) and [`schema/payloads/`](../schema/payloads/).

## Transport Framing

| Transport | Framing Mechanism | Typical Endpoint |
| --------- | ----------------- | ---------------- |
| **HTTP** (RPC) | HTTP POST body (`application/json`) | `POST http://127.0.0.1:9098/rpc` |
| **WebSocket** (push) | Text frames with JSON-RPC `on_event` | `ws://127.0.0.1:9098/rpc/ws` |

The daemon itself speaks **plain** HTTP/WS only. Production and Kubernetes should expose
the HTTP port behind an edge proxy (Ingress / NGINX / MetalLB+TLS) that terminates TLS as
`https` / `wss` and forwards plaintext to `:9098`. Language SDKs open `GET /rpc/ws`, hold
the hello `session_id`, and call `attach_listener` internally (`Queue.attach`). The daemon
pushes `on_event` on the same socket.

## Enforced Protocol Boundaries

Enforced by `make lint-protocol` (and documented for contributors in CONTRIBUTING /
`docs/agents/`).

1. **Schema Single Source of Truth**:
   - Methods: `schema/openrpc.json`
   - Payloads: `schema/payloads/*.schema.json`
2. **Never edit generated code**:
   - Rust: `src/proto/payloads.rs`, `client-rs/src/payloads.rs` (typify)
   - Python: `client-py/src/airbus_client/payloads.py` (datamodel-code-generator)
   - Client RPC method stubs: `client-rs/src/methods.rs`,
     `client-py/src/airbus_client/methods.py` (from `schema/openrpc.json`)
3. **Envelope isolation** — construct/inspect `jsonrpc` / `id` / `method` / `params` /
   `result` / `error` only in:
   - Daemon: `src/proto/rpc.rs`
   - Clients: `client-rs/src/protocol.rs`, `airbus_client/protocol.py`,
     `resources/ui/protocol.js`
   - Application, transport, and runtime must not touch wire fields directly.
4. **Validation**: the daemon enforces payload types (serde decode). Language clients
   encode/decode generated types and check envelopes only — they do not ship schema
   catalogs.
5. **Freshness**: `make lint-protocol` regenerates into a temp dir and diffs against
   committed files.

### Codegen

```bash
make generate
# payloads: typify + datamodel-codegen
# client methods: scripts/generate_client_methods.py ← openrpc.json
```
