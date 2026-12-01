#!/usr/bin/env python3
"""Slow multi-mode Airbus demo against HTTPS /rpc for watching the UI."""

from __future__ import annotations

import json
import socket
import subprocess
import sys
import threading
import time
import urllib.request
from dataclasses import dataclass, field

BASE = "https://prd-queue-airbus.internal.com.br/rpc"
PAUSE = 4.0  # seconds between visible UI steps
HOLD = 8.0  # linger so the UI can be inspected


def log(msg: str) -> None:
    print(f"[{time.strftime('%H:%M:%S')}] {msg}", flush=True)


def sleep(label: str, seconds: float = PAUSE) -> None:
    log(f"— pause {seconds:.0f}s ({label})")
    time.sleep(seconds)


def rpc(method: str, params=None, id: int = 1):
    body = {"jsonrpc": "2.0", "id": id, "method": method}
    if params is not None:
        body["params"] = params
    req = urllib.request.Request(
        BASE,
        data=json.dumps(body).encode(),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=20) as resp:
        doc = json.loads(resp.read().decode())
    if "error" in doc:
        raise RuntimeError(f"{method}: {doc['error']}")
    return doc["result"]


@dataclass
class PushListener:
    name: str
    events: list[dict] = field(default_factory=list)
    _thread: threading.Thread | None = None
    _sock: socket.socket | None = None
    _stop: bool = False
    port: int = 0

    def start(self) -> int:
        self._sock = socket.socket()
        self._sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self._sock.bind(("0.0.0.0", 0))
        self._sock.listen(16)
        self.port = self._sock.getsockname()[1]
        self._stop = False
        self._thread = threading.Thread(target=self._serve, daemon=True, name=self.name)
        self._thread.start()
        return self.port

    def _serve(self) -> None:
        assert self._sock is not None
        self._sock.settimeout(0.5)
        while not self._stop:
            try:
                conn, _ = self._sock.accept()
            except socket.timeout:
                continue
            except OSError:
                break
            with conn:
                conn.settimeout(5)
                buf = b""
                try:
                    while True:
                        chunk = conn.recv(8192)
                        if not chunk:
                            break
                        buf += chunk
                        if b"\n" in buf:
                            break
                        try:
                            json.loads(buf.decode())
                            break
                        except Exception:
                            pass
                except Exception:
                    continue
                try:
                    line = buf.decode().strip().split("\n", 1)[0]
                    req = json.loads(line)
                except Exception:
                    continue
                if req.get("method") != "on_event":
                    continue
                params = req.get("params") or {}
                self.events.append(params)
                event = params.get("event")
                log(f"  ← {self.name} got event: {event}")
                ack = {
                    "jsonrpc": "2.0",
                    "id": req.get("id"),
                    "result": {"status": "ok"},
                }
                try:
                    conn.sendall((json.dumps(ack) + "\n").encode())
                except OSError:
                    pass

    def stop(self) -> None:
        self._stop = True
        if self._sock is not None:
            try:
                self._sock.close()
            except OSError:
                pass
        if self._thread is not None:
            self._thread.join(timeout=2)


def listen_host() -> str:
    return subprocess.check_output(["hostname", "-I"], text=True).split()[0]


def attach(queue: str, listener: PushListener, host: str, **extra) -> dict:
    params = {"queue": queue, "host": host, "port": listener.port, **extra}
    result = rpc("attach_listener", params)
    log(f"  attach {listener.name} → {result}")
    return result


def phase_broadcast(host: str) -> str:
    queue = "demo-broadcast"
    log("=" * 60)
    log(f"PHASE 1/3  BROADCAST fan-out  queue={queue}")
    log("UI: watch 3 listeners all receive every event")
    log("=" * 60)

    rpc("create_queue", {"queue": queue, "mode": "broadcast"})
    log(f"created {queue} (broadcast)")
    sleep("queue visible in rail")

    listeners = [PushListener(f"bc-L{i}") for i in (1, 2, 3)]
    for li in listeners:
        li.start()
        attach(queue, li, host)
        sleep(f"{li.name} attached — listener_count should rise")

    log(f"list_listeners: {rpc('list_listeners', {'queue': queue})}")
    sleep("inspect listeners before posts")

    for n in range(1, 5):
        ev = {"type": "broadcast", "n": n, "msg": f"fan-out #{n}"}
        posted = rpc("post_event", {"queue": queue, "event": ev})
        log(f"posted {posted['id'][:8]}… {ev}")
        sleep("all 3 listeners should light up")

    log(
        "broadcast tallies: "
        + ", ".join(f"{li.name}={len(li.events)}" for li in listeners)
    )
    sleep("hold broadcast queue in UI", HOLD)
    for li in listeners:
        li.stop()
    return queue


def phase_fifo(host: str) -> str:
    queue = "demo-fifo"
    log("=" * 60)
    log(f"PHASE 2/3  FIFO competing workers  queue={queue}")
    log("UI: watch depth rise, then each job go to one worker (round-robin)")
    log("=" * 60)

    rpc(
        "create_queue",
        {
            "queue": queue,
            "mode": "fifo",
            "dispatch_strategy": "round_robin",
        },
    )
    log(f"created {queue} (fifo / round_robin)")
    sleep("queue visible in rail")

    workers = [PushListener(f"fifo-W{i}") for i in (1, 2)]
    for w in workers:
        w.start()
        attach(queue, w, host)
        sleep(f"{w.name} attached")

    log("posting 6 jobs slowly — depth should move 1→0 per delivery")
    for n in range(1, 7):
        ev = {"type": "job", "n": n, "payload": f"work-{n}"}
        posted = rpc("post_event", {"queue": queue, "event": ev})
        log(f"posted job #{n} id={posted['id'][:8]}…")
        sleep("one worker should claim it")

    log(
        "fifo tallies: "
        + ", ".join(f"{w.name}={len(w.events)}" for w in workers)
    )
    sleep("hold fifo queue in UI", HOLD)
    for w in workers:
        w.stop()
    return queue


def phase_duplex(host: str) -> str:
    queue = "demo-duplex"
    log("=" * 60)
    log(f"PHASE 3/3  FULL-DUPLEX host↔device  queue={queue}")
    log("UI: host posts → device receives; device posts → host receives")
    log("=" * 60)

    rpc("create_queue", {"queue": queue, "mode": "full-duplex"})
    log(f"created {queue} (full-duplex)")
    sleep("queue visible in rail")

    host_l = PushListener("duplex-HOST")
    device_l = PushListener("duplex-DEVICE")
    host_l.start()
    device_l.start()

    attach(queue, host_l, host, side="host")
    sleep("host side attached")
    attach(queue, device_l, host, side="device")
    sleep("device side attached — queue should be ready")
    log(f"ready: {rpc('queue_ready', {'queue': queue})}")

    for n in range(1, 4):
        ev = {"from": "host", "n": n, "msg": f"host→device #{n}"}
        posted = rpc("post_event", {"queue": queue, "event": ev, "side": "host"})
        log(f"HOST posted {posted['id'][:8]}… {ev}")
        sleep("DEVICE should receive")

    for n in range(1, 4):
        ev = {"from": "device", "n": n, "msg": f"device→host #{n}"}
        posted = rpc("post_event", {"queue": queue, "event": ev, "side": "device"})
        log(f"DEVICE posted {posted['id'][:8]}… {ev}")
        sleep("HOST should receive")

    log(
        f"duplex tallies: HOST={len(host_l.events)} DEVICE={len(device_l.events)}"
    )
    sleep("hold duplex queue in UI", HOLD)
    host_l.stop()
    device_l.stop()
    return queue


def main() -> int:
    host = listen_host()
    log(f"UI:     https://prd-queue-airbus.internal.com.br/")
    log(f"RPC:    {BASE}")
    log(f"listen: {host} (daemon dials back here)")
    log(f"pace:   {PAUSE:.0f}s between steps, {HOLD:.0f}s holds")
    log(f"ping:   {rpc('ping')}")
    sleep("open the UI now", 6.0)

    queues = []
    try:
        queues.append(phase_broadcast(host))
        queues.append(phase_fifo(host))
        queues.append(phase_duplex(host))

        log("=" * 60)
        log("ALL PHASES DONE — leaving queues up for final inspection")
        log(f"list_queues: {rpc('list_queues')}")
        sleep("final look in UI before cleanup", 12.0)
    finally:
        log("cleanup…")
        for q in queues:
            try:
                log(f"delete {q}: {rpc('delete_queue', {'queue': q})}")
                time.sleep(2)
            except Exception as exc:
                log(f"delete {q} failed: {exc}")
        log(f"final list_queues: {rpc('list_queues')}")
        log("done")
    return 0


if __name__ == "__main__":
    sys.exit(main())
