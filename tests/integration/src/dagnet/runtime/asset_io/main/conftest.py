"""Use independent worker caches and a local S3 protocol server."""

from collections.abc import Iterator
from pathlib import Path
from urllib.request import Request, urlopen
from uuid import uuid4

import pytest
from moto.server import ThreadedMotoServer


@pytest.fixture
def local(tmp_path: Path) -> str:
    return (tmp_path / "shared outputs").as_uri()


@pytest.fixture
def bucket(monkeypatch: pytest.MonkeyPatch) -> Iterator[str]:
    server: ThreadedMotoServer = ThreadedMotoServer(
        ip_address="127.0.0.1", port=0, verbose=False
    )
    server.start()
    try:
        endpoint: str = f"http://127.0.0.1:{server.get_host_and_port()[1]}"
        monkeypatch.setenv("AWS_ENDPOINT", endpoint)
        monkeypatch.setenv("AWS_ALLOW_HTTP", "true")
        monkeypatch.setenv("AWS_ACCESS_KEY_ID", "testing")
        monkeypatch.setenv("AWS_SECRET_ACCESS_KEY", "testing")
        monkeypatch.setenv("AWS_REGION", "us-east-1")
        name: str = f"orders-{uuid4().hex}"
        with urlopen(Request(f"{endpoint}/{name}", method="PUT"), timeout=5):
            yield f"s3://{name}/outputs"
    finally:
        server.stop()


@pytest.fixture(params=["local", "bucket"])
def uri(request: pytest.FixtureRequest) -> str:
    return request.getfixturevalue(request.param)
