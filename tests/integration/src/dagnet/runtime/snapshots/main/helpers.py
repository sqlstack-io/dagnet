"""Exercise the installed development server and publication client."""

import json
import os
import socket
import sqlite3
import subprocess
import sys
import time
from collections.abc import Callable, Iterator
from contextlib import closing, contextmanager
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from threading import Thread


@contextmanager
def replies(
    values: list,
    *,
    headers: tuple[tuple[str, str], ...] = (),
    receive: Callable = lambda headers: None,
) -> Iterator[tuple[str, list]]:
    requests: list = []

    class Handler(BaseHTTPRequestHandler):
        def answer(self) -> None:
            body: bytes = self.rfile.read(int(self.headers.get("Content-Length", 0)))
            requests.append((self.command, self.path, body))
            receive(self.headers)
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            for name, value in headers:
                self.send_header(name, value)
            self.end_headers()
            self.wfile.write(json.dumps(values.pop(0)).encode())

        def do_GET(self) -> None:
            self.answer()

        def do_POST(self) -> None:
            self.answer()

        def do_PUT(self) -> None:
            self.answer()

    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        thread: Thread = Thread(target=server.serve_forever)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}/control", requests
        finally:
            server.shutdown()
            thread.join()


def dev_trigger_state(project: Path, options: tuple[str, ...]) -> tuple[str] | None:
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port: int = listener.getsockname()[1]
    database: Path = project / ".dagnet/control.sqlite3"
    log: Path = project.parent / "dev.log"
    with log.open("w") as output:
        dev: subprocess.Popen = subprocess.Popen(
            [
                Path(sys.executable).with_name("dgn"),
                "dev",
                "--port",
                str(port),
                *options,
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
                state: tuple[str] | None = db.execute(
                    "SELECT status FROM dgn_trigger_state"
                ).fetchone()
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
    return state
