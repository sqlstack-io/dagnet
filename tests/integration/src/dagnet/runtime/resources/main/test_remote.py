"""A cold pool serves only the assets its local worker can safely bind."""

import json
import os
import secrets
import sqlite3
import subprocess
from contextlib import closing
from dataclasses import asdict
from pathlib import Path
from shutil import copy
from urllib.error import HTTPError
from urllib.request import Request, urlopen
from uuid import uuid4

import pytest
from uuid6 import uuid7

from dagnet._native import RemoteWorker
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.snapshots.classes.bundle_store import BundleStore
from dagnet.snapshots.main.pack_bundle import pack_bundle
from dagnet.snapshots.models import Bundle
from tests.integration.src.dagnet.runtime.resources.main._test_types import OverrideCase


@pytest.mark.parametrize(
    "test_case",
    [OverrideCase("idle exit", ("--idle-shutdown", "1s"), "succeeded")],
    ids=lambda case: case.description,
)
def test_given_a_cold_pool_when_drained_then_reject_underfunded_claims_and_release_leases(
    project: list[str], tmp_path: Path, test_case: OverrideCase
) -> None:
    root: Path = tmp_path / "control"
    root.mkdir()
    for name in ("project.py", "job.toml"):
        copy(Path("crates/dagnet-smoke/tests/smoke") / name, root)
    token: str = secrets.token_hex()
    dispatcher: str = secrets.token_hex()
    identity: str = str(uuid4())
    cpu: dict = {
        "unit_id": "cpu",
        "kind": "cpu",
        "capacity_micros": 1000000,
        "divisible": False,
        "memory_bytes": 0,
        "attributes": {},
    }
    principals: dict = {
        token: {"Worker": {"worker_id": identity, "pool": "compute"}},
        dispatcher: {"Dispatcher": {"pool": "compute", "scale_from_zero": [[cpu]]}},
    }
    with subprocess.Popen(
        [os.environ["DGN_BIN"], "dev"],
        cwd=root,
        env={"DGN_SMOKE_PRINCIPALS": json.dumps(principals)},
        stdout=subprocess.PIPE,
        text=True,
    ) as server:
        try:
            origin: str = server.stdout.readline().strip()
            (tmp_path / "worker.toml").write_text(
                f'[worker]\nserver="{origin}"\nidentity="{identity}"\npool="compute"\n'
            )
            checkout: Path = tmp_path / "checkout"
            checkout.mkdir()
            copy(tmp_path / "dagnet.toml", checkout)
            (checkout / "pyproject.toml").touch()
            (checkout / "uv.lock").touch()
            (checkout / "project.py").write_text("""
import os
from dagnet import asset, Resources
assert 'DGN_WORKER_TOKEN' not in os.environ
@asset(resources=Resources(cpu=1))
def orders(ctx):
    return [ctx.params['id'],ctx.resources.cpu,os.environ['CUDA_VISIBLE_DEVICES']]
""")
            archive: Path = tmp_path / "published"
            bundle: Bundle = pack_bundle(root=checkout, output=archive)
            BundleStore(
                open_artifact_store(project=tmp_path / "dagnet.toml", target="dev")
            ).put(bundle=bundle, source=archive)
            with (tmp_path / "worker.toml").open("a") as config:
                config.write(
                    f'env_mode="local"\n[worker.image_bundle]\ncode_hash="{bundle.code_hash}"\nenv_hash="{bundle.env_hash}"\nsize={bundle.size}\n'
                )
            (tmp_path / "project.py").write_text("raise AssertionError('unpublished')")
            client: RemoteWorker = RemoteWorker(origin, token, identity)
            report: dict = {
                "worker_id": identity,
                "pool": "compute",
                "units": [cpu],
                "enforcement": "watchdog",
                "environment": {"image": asdict(bundle)},
            }
            requests: list[Request] = []
            for cores in (2, 1):
                run: str = str(uuid7())
                invocation: dict = {
                    "location": str(uuid4()),
                    "snapshot": str(uuid4()),
                    "bundle": asdict(bundle),
                    "inputs": {},
                    "version": {"asset": "orders", "run_id": run},
                    "parameters": {"id": 42},
                    "resources": {"cpu": cores},
                }
                task: dict = {
                    "pool": "compute",
                    "task_id": str(uuid4()),
                    "placement_timeout_ms": 30000,
                    "request": {
                        "node": "orders",
                        "invocation": invocation,
                        "resources": {
                            "cpu": {
                                "amount_micros": 1000000,
                                "memory_bytes": 0,
                                "attributes": {},
                            }
                        },
                    },
                }
                request: Request = Request(
                    origin + "/api/v1/tasks",
                    json.dumps(task).encode(),
                    headers={
                        "Content-Type": "application/json",
                        "Authorization": "Bearer " + dispatcher,
                    },
                )
                requests.append(request)
            request = requests[0]
            with pytest.raises(HTTPError) as offline:
                urlopen(request, timeout=5)
            assert bundle.env_hash in offline.value.read().decode()
            for key in ("code_hash", "env_hash"):
                report["environment"]["image"] = {
                    **asdict(bundle),
                    key: "0" * 64,
                }
                client.heartbeat(json.dumps(report))
                with pytest.raises(HTTPError) as stale:
                    urlopen(request, timeout=5)
                assert bundle.env_hash in stale.value.read().decode()
            report["environment"]["image"] = asdict(bundle)
            client.heartbeat(json.dumps(report))
            for request in requests:
                with urlopen(request, timeout=5) as response:
                    assert response.status == 202
            report["environment"]["image"]["env_hash"] = "0" * 64
            client.heartbeat(json.dumps(report))
            assert json.loads(client.claim()) is None
            project[1] = "worker"
            result: subprocess.CompletedProcess = subprocess.run(
                [*project[:-1], *test_case.options],
                env={**os.environ, "DGN_WORKER_TOKEN": token},
                timeout=20,
                capture_output=True,
                text=True,
                check=True,
            )
            assert (
                "Lease does not cover" in result.stderr
                and "deregistered" in result.stderr
            )
            assert token not in result.stderr
        finally:
            server.kill()
    output: Path = tmp_path / f"outputs/artifacts/orders/v={run}/value.json"
    assert json.loads(output.read_text()) == [42, 1, ""]
    with closing(sqlite3.connect(root / ".dagnet/control.sqlite3")) as db:
        assert db.execute(
            "select outcome from dgn_tasks order by position"
        ).fetchall() == [("failed",), (test_case.expected_value,)]
        assert db.execute("select count(*) from dgn_resource_leases").fetchone() == (0,)
