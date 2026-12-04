"""Unit tests for Airbus endpoint env resolution (no live server)."""

from __future__ import annotations

import pytest

from airbus_client import RpcClient
from airbus_client.endpoint import airbus_http_base, airbus_url
from airbus_client.ws import http_base_to_ws_url, normalize_http_base


def test_airbus_endpoint_defaults(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("AIRBUS_URL", raising=False)
    monkeypatch.delenv("AIRBUS_HOST", raising=False)
    monkeypatch.delenv("AIRBUS_PORT", raising=False)
    assert airbus_http_base() == "http://127.0.0.1:9098"
    assert airbus_url() == "http://127.0.0.1:9098"


def test_airbus_endpoint_rejects_tcp_url(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("AIRBUS_URL", "10.0.0.2:19097")
    with pytest.raises(ValueError, match="http\\(s\\)"):
        airbus_http_base()


def test_airbus_endpoint_from_http_url(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("AIRBUS_URL", "http://10.0.0.2:9098/rpc")
    assert airbus_http_base() == "http://10.0.0.2:9098"
    assert airbus_url() == "http://10.0.0.2:9098"


def test_airbus_endpoint_from_host_port(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("AIRBUS_URL", raising=False)
    monkeypatch.setenv("AIRBUS_HOST", "localhost")
    monkeypatch.setenv("AIRBUS_PORT", "19098")
    assert airbus_http_base() == "http://localhost:19098"


def test_rpc_client_uses_env_defaults(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("AIRBUS_URL", "http://127.0.0.1:9099")
    client = RpcClient(timeout=1.5)
    assert client.host == "127.0.0.1"
    assert client.port == 9099
    assert client.http_base == "http://127.0.0.1:9099"
    assert client.timeout == 1.5


def test_rpc_client_from_http_url() -> None:
    client = RpcClient.from_url("https://queue.example/rpc", timeout=3.0)
    assert client.http_base == "https://queue.example"
    assert client.ws_url() == "wss://queue.example/rpc/ws"
    assert client.timeout == 3.0


def test_rpc_client_from_tcp_url_rejected() -> None:
    with pytest.raises(ValueError, match="http\\(s\\)"):
        RpcClient.from_url("10.1.2.3:4040", timeout=3.0)


def test_normalize_and_ws_helpers() -> None:
    assert normalize_http_base("http://127.0.0.1:9098/rpc") == "http://127.0.0.1:9098"
    assert http_base_to_ws_url("http://127.0.0.1:9098") == "ws://127.0.0.1:9098/rpc/ws"
    assert http_base_to_ws_url("https://prd.example") == "wss://prd.example/rpc/ws"
