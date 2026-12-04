"""Public airbus_client API.

Import from this package root for application use. Configure once via
``AIRBUS_URL`` or ``configure()``, then use ``Client`` / ``Queue``. The SDK owns
HTTP ``/rpc`` and WebSocket ``/rpc/ws`` (including session establishment).

``rpc``, ``protocol``, ``binary``, ``endpoint``, and ``ws`` are SDK internals.
"""

from airbus_client.binary import run_airbus
from airbus_client.client import Client
from airbus_client.config import configure, reset_configure
from airbus_client.payloads import (
    DispatchStrategy,
    DuplexSide,
    ListenerEventParams,
    QueueMode,
)
from airbus_client.protocol import RpcError
from airbus_client.queue import Queue
from airbus_client.rpc import EventListener
from airbus_client.server import start_server

__all__ = [
    "Client",
    "DispatchStrategy",
    "DuplexSide",
    "EventListener",
    "ListenerEventParams",
    "Queue",
    "QueueMode",
    "RpcError",
    "configure",
    "reset_configure",
    "run_airbus",
    "start_server",
]
