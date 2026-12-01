"""Resolve the Airbus HTTP endpoint from the environment.

Precedence: ``AIRBUS_URL`` (``http(s)://host[:port]``), else
``AIRBUS_HOST`` / ``AIRBUS_PORT`` as ``http://host:port``, else
``http://127.0.0.1:9098``.
"""

from __future__ import annotations

import os
from urllib.parse import urlparse

from airbus_client.ws import normalize_http_base

_DEFAULT_HOST = "127.0.0.1"
_DEFAULT_HTTP_PORT = 9098


def airbus_http_base() -> str:
    """Return the configured HTTP(S) base URL (no trailing ``/rpc``)."""
    url = os.environ.get("AIRBUS_URL", "").strip()
    if url:
        if not (url.startswith("http://") or url.startswith("https://")):
            raise ValueError(
                f"AIRBUS_URL must be http(s)://… (got {url!r}); "
                "example: http://127.0.0.1:9098"
            )
        return normalize_http_base(url)
    host = os.environ.get("AIRBUS_HOST", _DEFAULT_HOST)
    port = int(os.environ.get("AIRBUS_PORT", str(_DEFAULT_HTTP_PORT)))
    return f"http://{host}:{port}"


def airbus_url() -> str:
    """Return configured HTTP base URL."""
    return airbus_http_base()


def default_local_http_base() -> str:
    return f"http://{_DEFAULT_HOST}:{_DEFAULT_HTTP_PORT}"


def tcp_peer_from_http_base(http_base: str) -> tuple[str, int]:
    parsed = urlparse(http_base)
    host = parsed.hostname or _DEFAULT_HOST
    if parsed.port is not None:
        return host, parsed.port
    return host, 443 if parsed.scheme == "https" else 80
