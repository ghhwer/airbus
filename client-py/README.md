# airbus-client

Python SDK for the [Airbus](https://github.com/ghhwer/airbus) JSON-RPC event bus.

```bash
pip install airbus-client
```

```python
from airbus_client import RpcClient, Queue

client = RpcClient()  # prefer AIRBUS_URL=http://127.0.0.1:9098
assert client.ping() == "pong"
```

Endpoint: `AIRBUS_URL=http(s)://host:9098`. Push uses WebSocket `/rpc/ws` (no dial-back).
`https`/`wss` use stdlib TLS (typical behind Ingress / NGINX).

The daemon is distributed separately (container image or `cargo`/`make build`).
See the [repository README](https://github.com/ghhwer/airbus) for run instructions and
[docs/clients/python.md](../docs/clients/python.md) for usage (Queue, listen, batch).
