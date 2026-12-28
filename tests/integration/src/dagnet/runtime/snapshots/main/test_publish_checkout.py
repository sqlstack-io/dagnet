"""Check the installed client's upload and compile protocol without a deployed server."""

import hashlib
import json
from contextlib import nullcontext
from pathlib import Path
from uuid import uuid4

import pytest
from dagnet._native import PublicationClient

from dagnet.cli.main._publication import publish_checkout
from dagnet.snapshots.exceptions import SnapshotError
from tests.integration.src.dagnet.runtime.snapshots.main._test_types import (
    API_KEY_ENV,
    PublicationCase,
    PublisherCase,
)
from tests.integration.src.dagnet.runtime.snapshots.main.helpers import replies


@pytest.mark.parametrize(
    "test_case",
    [
        PublisherCase("host environment", None, "example"),
        PublisherCase("explicit key", "explicit", "explicit"),
    ],
    ids=lambda case: case.description,
)
def test_given_host_publisher_when_named_then_refuse_before_upload(
    monkeypatch: pytest.MonkeyPatch, test_case: PublisherCase
) -> None:
    monkeypatch.setenv(API_KEY_ENV, "other")
    monkeypatch.setenv("EXAMPLE_PUBLISHER", "example")
    received: list = []
    with replies([True], receive=received.append) as (origin, requests):
        client: PublicationClient = PublicationClient.for_default(
            (origin, test_case.credential),
            ("orders", "dev"),
            False,
            ("host", "EXAMPLE_PUBLISHER"),
        )
        with pytest.raises(ValueError, match="only the default"):
            client.prepare("review", (True, "{}"))
        with pytest.raises(ValueError, match="only the default"):
            client.request(["review", "requests"])
        client.prepare("default", (True, "{}"))
        assert json.loads(client.request(["default", "requests"])) is True
        assert len(requests) == 1
        assert received[0]["Authorization"] == f"Bearer {test_case.expected_key}"
        assert "x-dagnet-version" not in received[0]


@pytest.mark.parametrize(
    "test_case",
    [
        PublicationCase("compiled", {"generation": 2, "error": None}, nullcontext()),
        PublicationCase(
            "invalid",
            {"generation": None, "error": "invalid job"},
            pytest.raises(SnapshotError, match="invalid job"),
        ),
        PublicationCase(
            "retired", None, pytest.raises(SnapshotError, match="no longer exists")
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_repeated_content_when_publishing_then_upload_once_and_wait_for_compilation(
    tmp_path: Path, test_case: PublicationCase
) -> None:
    (tmp_path / "python/nodes").mkdir(parents=True)
    for name in (
        "dagnet_project.toml",
        "pyproject.toml",
        "python/nodes/orders.py",
        "uv.lock",
    ):
        (tmp_path / name).write_bytes(b"# orders\n")
    location: str = str(uuid4())
    first, second = str(uuid4()), str(uuid4())
    with replies(
        [
            False,
            True,
            first,
            {"generation": 1, "error": None},
            True,
            second,
            {"generation": None, "error": None},
            test_case.status,
        ]
    ) as (origin, requests):
        client: PublicationClient = PublicationClient(
            origin, "example", location, "orders"
        )
        assert publish_checkout(root=tmp_path, typed="review", client=client) == 1
        with test_case.expected_result:
            assert publish_checkout(root=tmp_path, typed="review", client=client) == 2
    archive: bytes = requests[1][2]
    digest: str = hashlib.sha256(archive).hexdigest()
    base: str = f"/control/api/v1/locations/{location}/targets/orders/snapshots/review"
    upload: str = f"{base}/bundles/{digest}/{len(archive)}"
    submit: str = f"{base}/requests"
    assert [(method, path) for method, path, _ in requests] == [
        ("GET", upload),
        ("PUT", upload),
        ("POST", submit),
        ("GET", f"{submit}/{first}"),
        ("GET", upload),
        ("POST", submit),
        ("GET", f"{submit}/{second}"),
        ("GET", f"{submit}/{second}"),
    ]
    assert (
        json.loads(requests[2][2])
        == json.loads(requests[5][2])
        == {
            "code_hash": digest,
            "env_hash": hashlib.sha256(b"# orders\n").hexdigest(),
            "size": len(archive),
            "branch": None,
            "commit": None,
            "dirty": False,
        }
    )
