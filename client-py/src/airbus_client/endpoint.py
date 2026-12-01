"""Resolve the Airbus endpoint from the environment.

Precedence: ``AIRBUS_URL``, else ``AIRBUS_HOST`` / ``AIRBUS_PORT``.

``AIRBUS_URL`` may be:

- ``http://host:9098`` / ``https://host`` — primary (JSON-RPC via ``POST /rpc``, push via ``/ws``)
- ``host:port`` — legacy TCP JSON-RPC (lab only; no WebSocket push on that port)
"""

from __future__ import annotations

import os
from urllib.parse import urlparse

from airbus_client.ws import normalize_http_base

_DEFAULT_HOST = "127.0.0.1"
_DEFAULT_HTTP_PORT = 9098
_DEFAULT_TCP_PORT = 9097


def parse_endpoint(url: str) -> tuple[str, int]:
    """Parse ``host:port`` into a host/port pair (legacy TCP)."""
    host, _, port_s = url.rpartition(":")
    if not host or not port_s.isdigit():
        raise ValueError(
            f"Airbus endpoint must be host:port (got {url!r}); example: 127.0.0.1:9097"
        )
    return host, int(port_s)


def airbus_http_base() -> str | None:
    """Return HTTP(S) base URL when ``AIRBUS_URL`` is http(s), else None."""
    url = os.environ.get("AIRBUS_URL", "").strip()
    if not url:
        return None
    if url.startswith("http://") or url.startswith("https://"):
        return normalize_http_base(url)
    return None


def airbus_endpoint() -> tuple[str, int]:
    """Resolve TCP host/port (legacy) from env when not using HTTP."""
    url = os.environ.get("AIRBUS_URL", "").strip()
    if url and not url.startswith("http://") and not url.startswith("https://"):
        return parse_endpoint(url)
    host = os.environ.get("AIRBUS_HOST", _DEFAULT_HOST)
    port = int(os.environ.get("AIRBUS_PORT", str(_DEFAULT_TCP_PORT)))
    return host, port


def airbus_url() -> str:
    """Return configured endpoint string (HTTP base or ``host:port``)."""
    http = airbus_http_base()
    if http is not None:
        return http
    host, port = airbus_endpoint()
    return f"{host}:{port}"


def default_local_http_base() -> str:
    return f"http://{_DEFAULT_HOST}:{_DEFAULT_HTTP_PORT}"


def tcp_peer_from_http_base(http_base: str) -> tuple[str, int]:
    parsed = urlparse(http_base)
    host = parsed.hostname or _DEFAULT_HOST
    if parsed.port is not None:
        return host, parsed.port
    return host, 443 if parsed.scheme == "https" else 80
