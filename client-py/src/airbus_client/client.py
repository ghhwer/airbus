"""Public Airbus connection context.

Owns the private RPC/WebSocket transport. Applications use ``Client`` and ``Queue``;
raw ``RpcClient`` / session attach stay SDK-internal.
"""

from __future__ import annotations

from typing import Any

from airbus_client.config import configured_timeout, resolve_http_base
from airbus_client.payloads import (
    AddParams,
    AddResult,
    CreateQueueParams,
    CreateQueueResult,
    DeleteQueueParams,
    DeleteQueueResult,
    ListListenersParams,
    ListListenersResult,
    ListQueuesResult,
    PeekEventsParams,
    PeekEventsResult,
    PingResult,
    PostEventParams,
    PostEventResult,
    QueueReadyParams,
    QueueReadyResult,
)
from airbus_client.rpc import Pending, RpcClient


class Client:
    """Connection to one Airbus daemon (HTTP RPC + derived WebSocket push)."""

    def __init__(self, timeout: float | None = None, *, url: str | None = None) -> None:
        base = resolve_http_base(url)
        to = configured_timeout(2.0) if timeout is None else timeout
        self._rpc = RpcClient(timeout=to, http_base=base)

    @classmethod
    def from_url(cls, url: str, *, timeout: float | None = None) -> Client:
        if not (url.startswith("http://") or url.startswith("https://")):
            raise ValueError(
                f"Airbus URL must be http(s)://… (got {url!r}); "
                "example: http://127.0.0.1:9098"
            )
        return cls(url=url, timeout=timeout)

    @property
    def http_base(self) -> str:
        return self._rpc.http_base

    @property
    def timeout(self) -> float:
        return self._rpc.timeout

    def batch(self) -> Any:
        return self._rpc.batch()

    def ping(self) -> PingResult | Pending[PingResult]:
        return self._rpc.ping()

    def add(self, params: AddParams) -> AddResult | Pending[AddResult]:
        return self._rpc.add(params)

    def create_queue(
        self, params: CreateQueueParams
    ) -> CreateQueueResult | Pending[CreateQueueResult]:
        return self._rpc.create_queue(params)

    def delete_queue(
        self, params: DeleteQueueParams
    ) -> DeleteQueueResult | Pending[DeleteQueueResult]:
        return self._rpc.delete_queue(params)

    def post_event(self, params: PostEventParams) -> PostEventResult | Pending[PostEventResult]:
        return self._rpc.post_event(params)

    def list_queues(self) -> ListQueuesResult | Pending[ListQueuesResult]:
        return self._rpc.list_queues()

    def peek_events(self, params: PeekEventsParams) -> PeekEventsResult | Pending[PeekEventsResult]:
        return self._rpc.peek_events(params)

    def list_listeners(
        self, params: ListListenersParams | None = None
    ) -> ListListenersResult | Pending[ListListenersResult]:
        return self._rpc.list_listeners(params)

    def queue_ready(
        self, params: QueueReadyParams
    ) -> QueueReadyResult | Pending[QueueReadyResult]:
        return self._rpc.queue_ready(params)
