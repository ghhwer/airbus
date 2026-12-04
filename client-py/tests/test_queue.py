"""Named-queue handle integration tests."""

from __future__ import annotations

import threading
import time
import uuid

import pytest

from airbus_client import Client, DispatchStrategy, DuplexSide, Queue, QueueMode
from airbus_client.payloads import DeleteQueueParams, QueueReadyParams
from airbus_client.protocol import RpcError


def test_full_duplex_cross_route(client: Client) -> None:
    name = f"duplex-{uuid.uuid4()}"
    a_got: list[dict] = []
    b_got: list[dict] = []
    ready = threading.Event()

    side_a = Queue(name, mode=QueueMode.full_duplex, client=client, side=DuplexSide.a)
    # Second construct with same config is idempotent ensure
    side_b = Queue(name, mode=QueueMode.full_duplex, client=client, side=DuplexSide.b)

    side_a.attach(lambda e: a_got.append(e))
    assert side_b.try_attach(lambda e: (b_got.append(e), ready.set())) is not None
    assert side_a.is_ready()

    assert side_a.post({"from": "a", "n": 1})
    assert ready.wait(timeout=2.0)
    assert b_got[-1]["event"]["from"] == "a"

    ready.clear()
    b_got.clear()

    def on_a(e: dict) -> None:
        a_got.append(e)
        ready.set()

    side_a.close()
    side_a.attach(on_a)
    assert side_b.post({"from": "b", "n": 2})
    assert ready.wait(timeout=2.0)
    assert a_got[-1]["event"]["from"] == "b"

    side_a.close()
    side_b.close()


def test_ensure_rejects_mode_mismatch(client: Client) -> None:
    name = f"mismatch-{uuid.uuid4()}"
    Queue(name, mode=QueueMode.fifo, client=client)
    with pytest.raises(RpcError, match="exists with mode="):
        Queue(name, mode=QueueMode.broadcast, client=client)


def test_ensure_rejects_strategy_mismatch(client: Client) -> None:
    name = f"strat-{uuid.uuid4()}"
    Queue(
        name,
        mode=QueueMode.fifo,
        dispatch_strategy=DispatchStrategy.round_robin,
        client=client,
    )
    with pytest.raises(RpcError, match="strategy="):
        Queue(
            name,
            mode=QueueMode.fifo,
            dispatch_strategy=DispatchStrategy.single_node,
            client=client,
        )


def test_try_attach_backs_off_when_queue_deleted(client: Client) -> None:
    name = f"missing-{uuid.uuid4()}"
    side_b = Queue(
        name, mode=QueueMode.full_duplex, client=client, side=DuplexSide.b
    )
    client.delete_queue(DeleteQueueParams(queue=name))
    assert side_b.try_attach(lambda _e: None) is None
    assert side_b.post({"n": 1}) is False
    assert side_b.is_ready() is False


def test_full_duplex_buffers_until_side_b_attaches(client: Client) -> None:
    name = f"buffer-{uuid.uuid4()}"
    got: list[dict] = []
    ready = threading.Event()

    side_a = Queue(name, mode=QueueMode.full_duplex, client=client, side=DuplexSide.a)
    side_a.attach(lambda _e: None)
    assert side_a.is_ready() is False
    assert side_a.post({"buffered": True})

    side_b = Queue(name, mode=QueueMode.full_duplex, client=client, side=DuplexSide.b)
    side_b.attach(lambda e: (got.append(e), ready.set()))
    assert side_a.is_ready()
    assert ready.wait(timeout=2.0)
    assert got[-1]["event"]["buffered"] is True

    time.sleep(0.05)
    side_a.close()
    side_b.close()


def test_fifo_and_broadcast_ready_when_ensured(client: Client) -> None:
    fifo_name = f"fifo-{uuid.uuid4()}"
    bcast_name = f"bcast-{uuid.uuid4()}"

    fifo = Queue(fifo_name, mode=QueueMode.fifo, client=client)
    assert fifo.is_ready() is True

    bcast = Queue(bcast_name, mode=QueueMode.broadcast, client=client)
    assert bcast.is_ready() is True

    assert client.queue_ready(QueueReadyParams(queue=fifo_name)).ready is True


def test_queue_delete(client: Client) -> None:
    name = f"gone-{uuid.uuid4()}"
    q = Queue(name, mode=QueueMode.broadcast, client=client)
    assert q.delete() is True
    assert q.is_ready() is False
    assert q.delete() is False
    assert q.post({"n": 1}) is False
