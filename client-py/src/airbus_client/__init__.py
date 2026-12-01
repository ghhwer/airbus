"""Public airbus_client API.

Import from this package root for application use. Wire ``*Params`` / ``*Result``
types live under ``airbus_client.payloads`` for raw RPC. ``protocol``,
``binary``, and ``endpoint`` are operational internals.

Endpoint defaults: ``AIRBUS_URL`` as ``http(s)://host[:port]`` (``POST /rpc`` +
``/ws`` push), or legacy ``host:port`` TCP. Prefer ``Queue(name, mode=...)``
which ensures the queue on construct (pass ``client=`` to reuse an ``RpcClient``).
"""

from airbus_client.binary import run_airbus
from airbus_client.payloads import (
    DispatchStrategy,
    DuplexSide,
    ListenerEventParams,
    QueueMode,
)
from airbus_client.queue import Queue
from airbus_client.rpc import EventListener, RpcClient, RpcError
from airbus_client.server import start_server

__all__ = [
    "DispatchStrategy",
    "DuplexSide",
    "EventListener",
    "ListenerEventParams",
    "Queue",
    "QueueMode",
    "RpcClient",
    "RpcError",
    "run_airbus",
    "start_server",
]
