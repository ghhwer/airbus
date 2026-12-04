"""Process-wide Airbus endpoint defaults."""

from __future__ import annotations

import threading
from dataclasses import dataclass

from airbus_client.endpoint import airbus_http_base
from airbus_client.ws import normalize_http_base

_lock = threading.Lock()


@dataclass(frozen=True)
class _Defaults:
    url: str | None = None
    timeout: float | None = None


_defaults = _Defaults()


def configure(*, url: str | None = None, timeout: float | None = None) -> None:
    """Set process defaults used when ``Client()`` / ``Queue(...)`` omit an explicit URL.

    Precedence for resolution: explicit constructor args → ``configure()`` →
    ``AIRBUS_URL`` → ``http://127.0.0.1:9098``.
    """
    global _defaults
    with _lock:
        cur = _defaults
        new_url = cur.url
        new_timeout = cur.timeout
        if url is not None:
            if not (url.startswith("http://") or url.startswith("https://")):
                raise ValueError(
                    f"Airbus URL must be http(s)://… (got {url!r}); "
                    "example: http://127.0.0.1:9098"
                )
            new_url = normalize_http_base(url)
        if timeout is not None:
            new_timeout = float(timeout)
        _defaults = _Defaults(url=new_url, timeout=new_timeout)


def reset_configure() -> None:
    """Clear process defaults (tests)."""
    global _defaults
    with _lock:
        _defaults = _Defaults()


def configured_timeout(default: float = 2.0) -> float:
    with _lock:
        return _defaults.timeout if _defaults.timeout is not None else default


def resolve_http_base(explicit: str | None = None) -> str:
    """Resolve HTTP(S) base: explicit → configure() → env → localhost default."""
    if explicit is not None:
        return normalize_http_base(explicit)
    with _lock:
        if _defaults.url is not None:
            return _defaults.url
    return airbus_http_base()
