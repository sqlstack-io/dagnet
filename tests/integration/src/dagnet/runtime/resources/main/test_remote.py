"""A cold pool serves only the assets its local worker can safely bind."""

import json
import os
import secrets
import sqlite3
import subprocess
from contextlib import closing
from pathlib import Path
from shutil import copy
from urllib.request import Request, urlopen
from uuid import uuid4

import pytest
from uuid6 import uuid7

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
    cpu: dict = dict(
        unit_id="cpu",
        kind="cpu",
        capacity_micros=1000000,
        divisible=False,
        memory_bytes=0,
        attributes={},
    )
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
            (tmp_path / "project.py").write_text("""
import os
from dagnet import asset, Resources
assert 'DGN_WORKER_TOKEN' not in os.environ
@asset(resources=Resources(cpu=1))
def orders(ctx):
    return [ctx.params['id'],ctx.resources.cpu,os.environ['CUDA_VISIBLE_DEVICES']]
""")
            for cores in (2, 1):
                run: str = str(uuid7())
                invocation: dict = dict(
                    inputs={},
                    version=dict(asset="orders", run_id=run),
                    parameters={"id": 42},
                    resources={"cpu": cores},
                )
                task: dict = dict(
                    pool="compute",
                    task_id=str(uuid4()),
                    placement_timeout_ms=30000,
                    request=dict(
                        node="orders",
                        invocation=invocation,
                        resources={
                            "cpu": dict(
                                amount_micros=1000000, memory_bytes=0, attributes={}
                            )
                        },
                    ),
                )
                with urlopen(
                    Request(
                        origin + "/api/v1/tasks",
                        json.dumps(task).encode(),
                        headers={
                            "Content-Type": "application/json",
                            "Authorization": "Bearer " + dispatcher,
                        },
                    ),
                    timeout=5,
                ) as response:
                    assert response.status == 202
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
