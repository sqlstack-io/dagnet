"""A scripted HTTP peer for the installed publication client."""

import json
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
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
