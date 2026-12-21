"""Concurrent processes must share one lease ledger and bind distinct cores."""

import json
import os
import sqlite3
import subprocess
import sys
from contextlib import closing
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.resources.main._test_types import OverrideCase


@pytest.mark.skipif(
    sys.platform != "linux" or len(os.sched_getaffinity(0)) < 2,
    reason="Linux MPS and two cores",
)
@pytest.mark.parametrize(
    "test_case",
    [OverrideCase("two shares", ("gpu=0.5",), "GPU-orders")],
    ids=lambda case: case.description,
)
def test_given_two_half_devices_when_running_then_share_one_gpu_and_different_cores(
    project: list[str],
    tmp_path: Path,
    test_case: OverrideCase,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    for name, command in {
        "nvidia-smi": "echo 'GPU-orders, NVIDIA A100, 40960, 40960'",
        "nvidia-cuda-mps-control": "read cmd && echo 1234",
    }.items():
        program: Path = tmp_path / name
        program.write_text(f"#!/bin/sh\n{command}\n")
        program.chmod(0o700)
    monkeypatch.setenv("PATH", str(tmp_path) + os.pathsep + os.environ["PATH"])
    monkeypatch.setenv("CUDA_VISIBLE_DEVICES", test_case.expected_value)
    (tmp_path / "worker.toml").write_text(
        '[resources.nvidia]\nsharing="mps"\nmax_shares_per_gpu=2\n'
    )
    (tmp_path / "project.py").write_text("""
import os, time, sqlite3
from pathlib import Path
from dagnet import asset, Resources

def rendezvous(name, peer):
    root = Path(__file__).parent
    (root/name).touch()
    until = time.monotonic() + 5
    while not (root/peer).exists():
        assert time.monotonic() < until
        time.sleep(0.02)
    with sqlite3.connect(root / ".dagnet/control.db") as db:
        peak = db.execute("select count(*), count(distinct worker_id) from dgn_resource_leases").fetchone()
    return [os.environ["CUDA_VISIBLE_DEVICES"], os.environ["CUDA_MPS_ACTIVE_THREAD_PERCENTAGE"], list(os.sched_getaffinity(0)), list(peak)]

@asset(resources=Resources(gpu=1))
def orders(ctx):
    return rendezvous("orders", "products")

@asset(resources=Resources(gpu=1))
def products(ctx):
    return rendezvous("products", "orders")

@asset(depends_on=[orders, products])
def summary(ctx, orders, products):
    assert ctx.resources is None
    return [orders[0], products[0]]
""")
    project[1] = "build"
    result: dict = json.loads(
        subprocess.check_output(
            [*project, "--resources", *test_case.options], timeout=15
        )
    )
    cores: set[int] = set()
    peaks: list[list[int]] = []
    for asset in ("orders", "products"):
        prefix: Path = tmp_path / "outputs/artifacts" / asset / f"v={result['run_id']}"
        device, share, affinity, peak = json.loads((prefix / "value.json").read_text())
        assert (
            device == test_case.expected_value and share == "50" and len(affinity) == 1
        )
        cores.update(affinity)
        peaks.append(peak)
    assert len(cores) == 2 and [2, 1] in peaks
    summary: Path = tmp_path / "outputs/artifacts/summary" / f"v={result['run_id']}"
    assert (
        json.loads((summary / "value.json").read_text())
        == [test_case.expected_value] * 2
    )
    with closing(sqlite3.connect(tmp_path / ".dagnet/control.db")) as db:
        assert db.execute("select count(*) from dgn_resource_leases").fetchone() == (0,)
