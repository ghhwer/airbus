# Embedded C++ client (Arduino / ESP32)

Poll-loop Airbus client with **generated typed payloads** (ArduinoJson). Wire protocol
matches the daemon OpenRPC catalog. Runtime JSON Schema validation stays on the daemon —
this package does not ship schema catalogs.

|           | Python / Rust                         | Embedded                             |
| --------- | ------------------------------------- | ------------------------------------ |
| Transport | HTTP `POST /rpc` + WebSocket `/ws`    | TCP `WiFiClient` / lwIP (RPC only)   |
| Events    | WebSocket push (`session_id`)         | **Not yet** — see limitations below  |
| Errors    | exceptions / `Result`                 | `bool` + `String& err`               |
| Ship      | PyPI / crates.io                      | `airbus-client-arduino-esp32-v*.zip` |


## Install from a GitHub Release

On each `v*` tag, CI attaches the PlatformIO zip:

```ini
; platformio.ini (ESP32)
lib_deps =
  https://github.com/ghhwer/airbus/releases/download/v0.3.0/airbus-client-arduino-esp32-v0.3.0.zip
```

Dependency: [ArduinoJson](https://arduinojson.org/) v7 (declared in `library.json`).

From this repo, pack locally with `make pack-client-embedded`. After schema edits:

```bash
make generate   # → client-embedded/include/airbus/payloads.h
```

## Connect and ping

TCP JSON-RPC against the daemon's **legacy** `:9097` port (or an HTTP reverse proxy that
forwards raw TCP). Prefer lab / LAN; Ingress half-close framing is not Ingress-safe.

```cpp
#include <airbus/embedded_rpc.h>

airbus::EmbeddedRpcClient rpc("192.168.1.10", 9097);
String err;
if (!rpc.ping(err)) {
  // err holds the failure message
}
```

Or:

```cpp
airbus::EmbeddedRpcClient rpc;
rpc.set_endpoint("192.168.1.10", 9097);
rpc.set_timeout_ms(8000);
```

## Create a queue and publish

```cpp
airbus::CreateQueueParams create;
create.queue = "esp32_jobs";
create.has_mode = true;
create.mode = airbus::QueueMode::Fifo;
create.has_dispatch_strategy = true;
create.dispatch_strategy = airbus::DispatchStrategy::SingleNode;
airbus::CreateQueueResult created;
if (!rpc.create_queue(create, created, err)) {
  // handle err
}

airbus::PostEventParams post;
post.queue = "esp32_jobs";
post.event["hello"] = "from_esp32";
airbus::PostEventResult posted;
rpc.post_event(post, posted, err);
// posted.id is a UUIDv7 string
```

Optional fields use `has_*` flags (ArduinoJson codegen). Queue mode rules:
[Queues & Dispatch](../queues-and-dispatch.md).

## Attach / push — status in 0.3.0

`attach_listener` now takes a WebSocket **`session_id`** (not host/port). Python and Rust
SDKs open `GET /ws` for you. The embedded package still ships TCP RPC helpers and
generated `AttachListenerParams.session_id`, but **does not yet implement a WebSocket
client** for MCU push.

Until that lands: use the MCU as a **publisher** (create/post/list/peek over TCP), and
attach listeners from Python/Rust (or another WS-capable peer). Dial-back
`EmbeddedEventListener` + host/port attach is obsolete against a 0.3.0 daemon.

## Method surface

Typed helpers: `ping`, `add`, `create_queue`, `delete_queue`, `post_event`, `list_queues`,
`peek_events`, `attach_listener`, `detach_listener`, `list_listeners`, `queue_ready`,
plus `listener_is_active`. Raw escape hatch: `call(method, params, result, err)`.

## Design notes and limitations

1. **No schema validation on device** — trust the daemon; field names come from codegen.
2. **Poll, don't thread** — avoids fighting AsyncTCP / `WiFiServer` stacks.
3. **No WebSocket push yet** — MCU attach against 0.3.0 needs a future WS client.
4. **Framing (TCP RPC)** — request: JSON + optional `\n` + half-close; response until EOF.

Package README: [`client-embedded/README.md`](../../client-embedded/README.md).
