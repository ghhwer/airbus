"""Unit tests for Airbus endpoint env resolution (no live server)."""

from __future__ import annotations

from unittest.mock import MagicMock, patch

import pytest

from airbus_client import RpcClient
from airbus_client.endpoint import airbus_http_base, airbus_url
from airbus_client.ws import WebSocketClient, WebSocketError, http_base_to_ws_url, normalize_http_base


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


def test_websocket_connect_wraps_tls_for_wss() -> None:
    raw = MagicMock()
    tls = MagicMock()
    tls.recv.side_effect = [
        (
            b"HTTP/1.1 101 Switching Protocols\r\n"
            b"Upgrade: websocket\r\n"
            b"Connection: Upgrade\r\n"
            b"Sec-WebSocket-Accept: unused\r\n"
            b"\r\n"
        ),
    ]
    ctx = MagicMock()
    ctx.wrap_socket.return_value = tls

    with (
        patch("airbus_client.ws.socket.create_connection", return_value=raw) as connect,
        patch("airbus_client.ws.ssl.create_default_context", return_value=ctx),
    ):
        client = WebSocketClient.connect("wss://queue.example/rpc/ws", timeout=1.0)

    connect.assert_called_once_with(("queue.example", 443), timeout=1.0)
    ctx.wrap_socket.assert_called_once_with(raw, server_hostname="queue.example")
    sent = tls.sendall.call_args.args[0].decode()
    assert "Host: queue.example\r\n" in sent
    assert "GET /rpc/ws HTTP/1.1\r\n" in sent
    client.close()


def test_websocket_connect_rejects_non_ws_scheme() -> None:
    with pytest.raises(WebSocketError, match="unsupported websocket url"):
        WebSocketClient.connect("http://queue.example/rpc/ws")
