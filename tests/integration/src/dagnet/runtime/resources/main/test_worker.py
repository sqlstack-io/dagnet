"""Exercise sized execution through an installed worker, including its children."""

import json
import sqlite3
import subprocess
from contextlib import closing
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.resources.main._test_types import OverrideCase


@pytest.mark.parametrize(
    "test_case",
    [OverrideCase("worker", ("memory=512Mi",), "summary")],
    ids=lambda case: case.description,
)
def test_given_a_sized_asset_when_building_then_bind_before_import_and_cache_by_request(
    project: list[str], tmp_path: Path, test_case: OverrideCase
) -> None:
    project[1] = "build"
    (tmp_path / "project.py").write_text("""
import os
import sqlite3
import sys
from pathlib import Path
from dagnet import asset

threads = os.getenv("OMP_NUM_THREADS")

@asset(cache=True)
def orders(ctx):
    assert ctx.resources is None
    return os.getpid()

@asset(depends_on=orders, resources="small", cache=True)
def summary(ctx, orders):
    assert orders != os.getpid()
    assert os.environ["CUDA_VISIBLE_DEVICES"] == ""
    with sqlite3.connect(Path(__file__).parent / ".dagnet/control.db") as db:
        assert db.execute("SELECT count(*) FROM dgn_resource_leases").fetchone() == (1,)
    assert threads == str(ctx.resources.cpu) == os.environ["POLARS_MAX_THREADS"] == "1"
    if sys.platform == "linux":
        assert len(os.sched_getaffinity(0)) == 1
        assert int(Path("/proc/self/oom_score_adj").read_text()) >= 900
    return ctx.resources.memory
""")
    command: list[str] = [*project, "+summary", "--resources", *test_case.options]
    result: dict = json.loads(subprocess.check_output(command))
    assert not result["assets"]["summary"]["cached"]
    assert set(result["assets"]) == {"orders", test_case.expected_value}
    assert json.loads(subprocess.check_output(command))["assets"]["summary"]["cached"]
    command[-1] = "memory=384Mi"
    assert not json.loads(subprocess.check_output(command))["assets"]["summary"][
        "cached"
    ]
    with closing(sqlite3.connect(tmp_path / ".dagnet/control.db")) as db:
        assert db.execute(
            "SELECT outcome FROM dgn_tasks ORDER BY position"
        ).fetchall() == [("succeeded",), ("succeeded",)]
        assert db.execute("SELECT count(*) FROM dgn_resource_leases").fetchone() == (0,)


@pytest.mark.parametrize(
    "test_case",
    [OverrideCase("descendant", ("memory=128Mi",), "leased 134217728 bytes")],
    ids=lambda case: case.description,
)
def test_given_a_descendant_over_budget_when_building_then_fail_with_both_amounts(
    project: list[str], tmp_path: Path, test_case: OverrideCase
) -> None:
    project[1] = "build"
    (tmp_path / "project.py").write_text("""
import sys
import subprocess
from dagnet import asset

@asset(resources="small")
def orders(ctx):
    subprocess.run([sys.executable, "-c", "import time; data=bytearray(140*1024**2); time.sleep(15)"], check=True)
    return 1
""")
    result: subprocess.CompletedProcess = subprocess.run(
        [*project, "--resources", *test_case.options],
        capture_output=True,
        text=True,
        timeout=12,
    )
    assert result.returncode == 1 and not result.stdout
    assert "orders used" in result.stderr and test_case.expected_value in result.stderr
    with closing(sqlite3.connect(tmp_path / ".dagnet/control.db")) as db:
        assert db.execute("SELECT outcome FROM dgn_tasks").fetchall() == [("failed",)]
        assert db.execute("SELECT count(*) FROM dgn_resource_leases").fetchone() == (0,)


@pytest.mark.parametrize(
    "test_case",
    [
        OverrideCase("cpu", ("cpu=999999",), "Cannot place orders"),
        OverrideCase("memory", ("memory=999999999Gi",), "Cannot place orders"),
    ],
    ids=lambda case: case.description,
)
def test_given_insufficient_capacity_when_building_then_no_asset_runs(
    project: list[str],
    test_case: OverrideCase,
) -> None:
    project[1] = "build"
    result: subprocess.CompletedProcess = subprocess.run(
        [*project, "orders", "--resources", *test_case.options],
        capture_output=True,
        text=True,
    )
    assert result.returncode == 1 and test_case.expected_value in result.stderr
    assert "asset executed" not in result.stderr
