"""Exercise the installed local session, including the real signal handler."""

import os
import shutil
import socket
import sqlite3
import subprocess
import sys
import time
from contextlib import closing
from http.client import HTTPConnection
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.snapshots.main._test_types import (
    DevelopmentCase,
)


@pytest.mark.parametrize(
    "test_case",
    [
        DevelopmentCase("default", (), "paused"),
        DevelopmentCase("explicit activation", ("--triggers",), "running"),
        DevelopmentCase("no scheduler", ("--no-scheduler",), "paused"),
    ],
    ids=lambda case: case.description,
)
def test_given_a_project_when_dev_starts_then_it_publishes_and_stops(
    tmp_path: Path, test_case: DevelopmentCase
) -> None:
    project: Path = shutil.copytree(
        "crates/dagnet-cli/tests/dispatch/orders", tmp_path / "orders"
    )
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port: int = listener.getsockname()[1]
    database: Path = project / ".dagnet/control.sqlite3"
    log: Path = tmp_path / "dev.log"
    with log.open("w") as output:
        dev: subprocess.Popen = subprocess.Popen(
            [
                Path(sys.executable).with_name("dgn"),
                "dev",
                "--port",
                str(port),
                *test_case.options,
            ],
            cwd=project,
            env={**os.environ, "ORDER_COUNT": "17"},
            stdout=output,
            stderr=subprocess.STDOUT,
        )
        try:
            deadline: float = time.monotonic() + 20
            while "ready  http://" not in log.read_text():
                assert dev.poll() is None and time.monotonic() < deadline, (
                    log.read_text()
                )
                time.sleep(0.05)
            with closing(sqlite3.connect(database)) as db:
                assert db.execute(
                    "SELECT status FROM dgn_trigger_state"
                ).fetchone() == (test_case.expected_status,)
            with closing(HTTPConnection("127.0.0.1", port, timeout=3)) as client:
                client.request("GET", "/livez")
                assert client.getresponse().status == 200
            with closing(HTTPConnection("127.0.0.1", port, timeout=3)) as client:
                client.request(
                    "GET", "/api/openapi.json", headers={"Host": "unknown.example.com"}
                )
                assert client.getresponse().status == 403
        finally:
            dev.terminate()
            dev.wait(timeout=5)
    assert dev.returncode == 143, log.read_text()
    assert "dgn dev stopped" in log.read_text()
