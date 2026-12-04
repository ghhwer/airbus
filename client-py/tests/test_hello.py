"""CLI smoke against a live Airbus binary."""

import subprocess

from airbus_client.binary import airbus_bin


def test_requires_http() -> None:
    result = subprocess.run(
        [str(airbus_bin())],
        capture_output=True,
        text=True,
    )
    assert result.returncode == 1
    assert "[info] Airbus!" in result.stderr
    assert "usage: airbus --http" in result.stderr
