"""Integration tests: spawn the Airbus binary and speak JSON-RPC over HTTP + WS."""

from collections.abc import Iterator

import pytest

from airbus_client import Client, start_server
from airbus_client.rpc import RpcClient


@pytest.fixture(scope="module")
def client() -> Iterator[Client]:
    with start_server() as c:
        yield c


@pytest.fixture(scope="module")
def rpc(client: Client) -> RpcClient:
    """Private transport for protocol-level tests (not the public app API)."""
    return client._rpc
