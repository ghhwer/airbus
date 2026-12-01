# airbus-client (Arduino / ESP32)

Poll-loop Airbus client for MCUs with **generated typed payloads** (ArduinoJson).
Wire protocol matches the daemon OpenRPC catalog. Runtime JSON Schema validation is
daemon-side only — this package does not ship schema catalogs.

| | Python (`client-py`) | Embedded (this package) |
|--|----------------------|-------------------------|
| JSON | pydantic typed payloads | ArduinoJson typed payloads (`payloads.h`) |
| Role | Full client (publish + listen) | Full typed method surface |
| Transport | HTTP `POST /rpc` + WebSocket `/ws` | Same (plain `http`/`ws`; TLS at Ingress) |
| Events | WebSocket push (`session_id`) | `listener.poll()` in `loop()` |
| Errors | exceptions | `bool` + `String& err` |
| Ship | PyPI `airbus-client` | `airbus-client-arduino-esp32-v*.zip` |

## Install from a GitHub Release

```ini
; platformio.ini
lib_deps =
  https://github.com/ghhwer/airbus/releases/download/v0.3.0/airbus-client-arduino-esp32-v0.3.0.zip
```

Dependency: [ArduinoJson](https://arduinojson.org/) v7 (declared in `library.json`).

Regenerate types after schema edits (from the airbus repo):

```bash
make generate   # → client-embedded/include/airbus/payloads.h
```

## Usage

```cpp
#include <airbus/embedded_rpc.h>
#include <airbus/embedded_listener.h>

airbus::EmbeddedRpcClient rpc;
rpc.set_http_endpoint("192.168.1.10", 9098);  // POST /rpc
String err;
rpc.ping(err);

airbus::CreateQueueParams create;
create.queue = "jobs";
create.has_mode = true;
create.mode = airbus::QueueMode::Fifo;
airbus::CreateQueueResult created;
rpc.create_queue(create, created, err);

airbus::EmbeddedEventListener listener;
listener.set_on_event([](const airbus::ListenerEventParams& p, void*) {
  // handle p.id / p.event; ack is sent after this callback returns
}, nullptr);
listener.connect("192.168.1.10", 9098, "/ws");  // hello → session_id

airbus::AttachListenerParams attach;
attach.queue = "jobs";
attach.session_id = listener.session_id();
airbus::AttachListenerResult attached;
rpc.attach_listener(attach, attached, err);

void loop() {
  listener.poll();
}
```

See `examples/esp32_listener/` for a minimal sketch (includes `post_event`), and
[docs/clients/embedded.md](../docs/clients/embedded.md) for the full usage guide.

## Design notes

1. **No schema validation on device** — trust the daemon; types come from codegen.
2. **Poll, don't thread** — WebSocket client + `poll()` avoids fighting AsyncTCP stacks.
3. **Ack after callback** — reply `{status:"ok"}` once the app callback returns.
4. **HTTP + WS** — prefer `:9098` (`/rpc` + `/ws`). Legacy TCP `:9097` via `set_endpoint`
   is RPC-only (no push). Plain `ws://`/`http://` only; terminate TLS at Ingress.
5. **Health** — periodically call `listener_is_active` and re-open `/ws` + `attach` if
   missing / `active:false`.

## Limitations (v1)

- **No schema validation on device.** OpenRPC / JSON Schema catalogs are not shipped.
  The daemon remains the runtime validator; `make generate` keeps typed field names
  in sync with `schema/`.
- ArduinoJson still heap-allocates `JsonDocument` / `String` — dropping nlohmann +
  embedded schema blobs is what fixed ESP32 OOM, not a zero-heap design.
- **No native TLS** on the MCU client (`https`/`wss`); put TLS at the proxy.

## Method surface

Typed helpers: `ping`, `add`, `create_queue`, `delete_queue`, `post_event`, `list_queues`,
`peek_events`, `attach_listener`, `detach_listener`, `list_listeners`, `queue_ready`,
plus convenience `listener_is_active`. Raw `call()` for escape hatches.
