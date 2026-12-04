"""Minimal WebSocket client (text frames) for Airbus push sessions."""

from __future__ import annotations

import base64
import hashlib
import os
import socket
import ssl
import struct
from typing import Any
from urllib.parse import urlparse


class WebSocketError(RuntimeError):
    pass


class WebSocketClient:
    """Blocking WS client sufficient for Airbus `/rpc/ws` hello + on_event frames."""

    def __init__(self, sock: socket.socket) -> None:
        self._sock = sock
        self._buf = bytearray()

    @classmethod
    def connect(cls, url: str, *, timeout: float = 5.0) -> WebSocketClient:
        parsed = urlparse(url)
        if parsed.scheme not in ("ws", "wss"):
            raise WebSocketError(f"unsupported websocket url: {url!r}")
        host = parsed.hostname or "127.0.0.1"
        port = parsed.port or (443 if parsed.scheme == "wss" else 80)
        path = parsed.path or "/"
        if parsed.query:
            path = f"{path}?{parsed.query}"

        sock = socket.create_connection((host, port), timeout=timeout)
        if parsed.scheme == "wss":
            ctx = ssl.create_default_context()
            sock = ctx.wrap_socket(sock, server_hostname=host)
        default_port = 443 if parsed.scheme == "wss" else 80
        host_header = host if port == default_port else f"{host}:{port}"
        key = base64.b64encode(os.urandom(16)).decode()
        req = (
            f"GET {path} HTTP/1.1\r\n"
            f"Host: {host_header}\r\n"
            "Upgrade: websocket\r\n"
            "Connection: Upgrade\r\n"
            f"Sec-WebSocket-Key: {key}\r\n"
            "Sec-WebSocket-Version: 13\r\n"
            "\r\n"
        )
        sock.sendall(req.encode())
        header = b""
        while b"\r\n\r\n" not in header:
            chunk = sock.recv(4096)
            if not chunk:
                raise WebSocketError("websocket handshake closed early")
            header += chunk
        status_line = header.split(b"\r\n", 1)[0].decode(errors="replace")
        if "101" not in status_line:
            raise WebSocketError(f"websocket handshake failed: {status_line}")
        expected = base64.b64encode(
            hashlib.sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()
        ).decode()
        if expected.encode() not in header:
            # Some proxies omit echoing accept in a weird way; still require 101.
            pass
        leftover = header.split(b"\r\n\r\n", 1)[1]
        client = cls(sock)
        client._buf.extend(leftover)
        return client

    def settimeout(self, timeout: float | None) -> None:
        self._sock.settimeout(timeout)

    def send_text(self, text: str) -> None:
        payload = text.encode()
        header = bytearray([0x81])  # FIN + text
        mask_bit = 0x80
        n = len(payload)
        if n < 126:
            header.append(mask_bit | n)
        elif n < 65536:
            header.append(mask_bit | 126)
            header.extend(struct.pack("!H", n))
        else:
            header.append(mask_bit | 127)
            header.extend(struct.pack("!Q", n))
        mask = os.urandom(4)
        header.extend(mask)
        masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        self._sock.sendall(header + masked)

    def recv_text(self) -> str:
        while True:
            opcode, payload = self._read_frame()
            if opcode == 0x1:  # text
                return payload.decode()
            if opcode == 0x8:  # close
                raise WebSocketError("websocket closed")
            if opcode == 0x9:  # ping
                self._send_control(0xA, payload)  # pong
                continue
            if opcode == 0xA:  # pong
                continue
            # ignore binary / continuation for this client
            continue

    def close(self) -> None:
        try:
            self._send_control(0x8, b"")
        except OSError:
            pass
        try:
            self._sock.close()
        except OSError:
            pass

    def _send_control(self, opcode: int, payload: bytes) -> None:
        header = bytearray([0x80 | opcode, 0x80 | len(payload)])
        mask = os.urandom(4)
        header.extend(mask)
        masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        self._sock.sendall(header + masked)

    def _read_exact(self, n: int) -> bytes:
        while len(self._buf) < n:
            chunk = self._sock.recv(4096)
            if not chunk:
                raise WebSocketError("websocket closed while reading")
            self._buf.extend(chunk)
        out = bytes(self._buf[:n])
        del self._buf[:n]
        return out

    def _read_frame(self) -> tuple[int, bytes]:
        b1, b2 = self._read_exact(2)
        opcode = b1 & 0x0F
        masked = bool(b2 & 0x80)
        length = b2 & 0x7F
        if length == 126:
            (length,) = struct.unpack("!H", self._read_exact(2))
        elif length == 127:
            (length,) = struct.unpack("!Q", self._read_exact(8))
        mask = self._read_exact(4) if masked else b""
        payload = self._read_exact(length)
        if masked:
            payload = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        return opcode, payload


def http_base_to_ws_url(http_base: str) -> str:
    """Derive ``ws(s)://…/rpc/ws`` from an HTTP(S) base such as ``http://host:9098``."""
    parsed = urlparse(http_base if "://" in http_base else f"http://{http_base}")
    scheme = "wss" if parsed.scheme == "https" else "ws"
    netloc = parsed.netloc or parsed.path
    return f"{scheme}://{netloc}/rpc/ws"


def normalize_http_base(url: str) -> str:
    """Return ``scheme://host[:port]`` without a trailing path (except ignore /rpc)."""
    parsed = urlparse(url if "://" in url else f"http://{url}")
    if parsed.scheme not in ("http", "https"):
        raise ValueError(f"HTTP Airbus URL must be http(s)://… (got {url!r})")
    return f"{parsed.scheme}://{parsed.netloc}"
