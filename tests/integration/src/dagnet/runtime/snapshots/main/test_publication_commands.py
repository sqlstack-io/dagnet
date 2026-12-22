"""Exercise both installed commands over HTTP, with only the control API scripted."""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path
from uuid import uuid4

import pytest

from tests.integration.src.dagnet.runtime.snapshots.main._test_types import (
    GenerationCase,
)
from tests.integration.src.dagnet.runtime.snapshots.main.helpers import replies


@pytest.mark.parametrize(
    "test_case",
    [
        GenerationCase("branch", "review", None),
        GenerationCase(
            "scheduled",
            "default",
            {
                "readers": {
                    "description": "View orders",
                    "grants": [
                        {
                            "nodes": ["tag:daily"],
                            "permissions": ["view"],
                            "resolved_nodes": {
                                "tag:daily": ["asset:orders", "check:counted"]
                            },
                        }
                    ],
                }
            },
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_uploaded_checkout_when_location_compiles_then_only_default_supplies_roles(
    tmp_path: Path, test_case: GenerationCase
) -> None:
    executable: Path = Path(sys.executable).with_name("dgn")
    root: Path = shutil.copytree(
        Path("crates/dagnet-cli/tests/dispatch/orders"), tmp_path / "orders"
    )
    (root / "roles.toml").write_text(
        '[roles.readers]\ndescription="View orders"\n[[roles.readers.grants]]\nnodes=["tag:daily"]\npermissions=["view"]\n'
    )
    (root / "python/nodes/credentials.py").write_text(
        'import os\nassert not {"DAGNET_LOCATION_TOKEN", "DAGNET_API_KEY", "DAGNET_CONTROL_DATABASE_URL"}.intersection(os.environ)\n'
    )
    identity: str = str(uuid4())
    scope: list[str] = ["--location-id", str(uuid4()), "--target", "local", "--server"]
    env: dict = {
        **os.environ,
        "HOME": str(tmp_path),
        "DAGNET_API_KEY": "example",
        "DAGNET_CONTROL_DATABASE_URL": "private",
    }
    with replies([False, True, identity, {"generation": 1, "error": None}]) as (
        origin,
        calls,
    ):
        publication: subprocess.CompletedProcess = subprocess.run(
            [executable, "publish", "--snapshot", test_case.typed, *scope, origin],
            cwd=root,
            env=env,
            capture_output=True,
            text=True,
            timeout=20,
            check=True,
        )
        assert (
            f"Published snapshot {test_case.typed}, generation 1" in publication.stdout
        )
    source: dict = json.loads(calls[2][2])
    archive: Path = tmp_path / "bundles" / f"{source['code_hash']}.tar.zst"
    archive.parent.mkdir()
    archive.write_bytes(calls[1][2])
    source["uri"] = archive.as_uri()
    expected_hash: str = hashlib.sha256(
        (root / "python/nodes/orders.py").read_bytes()
    ).hexdigest()
    bad: bytes = b"not an archive"
    digest: str = hashlib.sha256(bad).hexdigest()
    damaged: Path = archive.with_name(f"{digest}.tar.zst")
    damaged.write_bytes(bad)
    shutil.rmtree(root)
    pending: dict = {
        "name": test_case.typed,
        "source": source,
        "snapshot_id": identity,
    }
    invalid: dict = {
        **pending,
        "snapshot_id": str(uuid4()),
        "source": {
            **source,
            "uri": damaged.as_uri(),
            "code_hash": digest,
            "size": len(bad),
        },
    }
    with replies([invalid, None, pending, 1, None, None]) as (origin, requests):
        process: subprocess.Popen = subprocess.Popen(
            [executable, "location", "serve", *scope, origin],
            cwd=tmp_path,
            env={**env, "DAGNET_LOCATION_TOKEN": "location"},
        )
        try:
            end: float = time.monotonic() + 30
            while (
                len(requests) < 5 and process.poll() is None and time.monotonic() < end
            ):
                time.sleep(0.05)
            assert len(requests) >= 5
        finally:
            process.terminate()
            process.wait(timeout=5)
    assert "Err" in json.loads(requests[1][2])
    assert requests[3][1].endswith(f"/{test_case.typed}/requests/{identity}")
    result: dict = json.loads(requests[3][2])
    assert "Ok" in result, result
    graph: dict = result["Ok"]
    nodes: dict = {node["id"]: node for node in graph["nodes"]}
    assert nodes["asset:orders"]["source_hash"] == expected_hash
    assert nodes["check:counted"]["depends_on"] == ["asset:orders"]
    assert graph["jobs"]["orders_job"]["select"] == "tag:daily"
    assert "asset:orders" in graph["jobs"]["orders_job"]["selection"]
    assert graph["schedules"]["orders_job"]["schedule"] == {
        "kind": "cron",
        "expression": "* * * * *",
        "timezone": "UTC",
    }
    assert graph["edges"] == [{"from_id": "asset:orders", "to_id": "check:counted"}]
    assert graph.get("roles") == test_case.expected_roles
