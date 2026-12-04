# airbus-client

Python SDK for the [Airbus](https://github.com/ghhwer/airbus) JSON-RPC event bus.

```bash
pip install airbus-client
```

```python
from airbus_client import Client, Queue, QueueMode

client = Client()  # prefer AIRBUS_URL=http://127.0.0.1:9098 (or configure())
assert client.ping() == "pong"

q = Queue("jobs", mode=QueueMode.fifo, client=client)
q.attach(lambda e: print(e["event"]))
q.post({"n": 1})
```

Endpoint: `AIRBUS_URL=http(s)://host:9098` or `configure(url=…)`. One base covers
`POST /rpc` and WebSocket push (`/rpc/ws`); the SDK owns session setup.
`https`/`wss` use stdlib TLS (typical behind Ingress / NGINX).

The daemon is distributed separately (container image or `cargo`/`make build`).
See the [repository README](https://github.com/ghhwer/airbus) for run instructions and
[docs/clients/python.md](../docs/clients/python.md) for usage.
