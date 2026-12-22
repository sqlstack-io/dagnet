"""Exercise a pool and interrupt its workers through the installed command."""

import json
import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 2)], ids=lambda case: case.description
)
def test_given_a_parallel_build_when_the_target_deadline_expires_then_both_callbacks_run(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    project: Path = tmp_path / "dagnet_project.toml"
    project.write_text("""
default_target = "dev"
[targets.dev]
artifact_store = "file://outputs"
concurrency = 1
""")
    (nodes / "orders.py").write_text("""
from threading import Barrier, Event
from pathlib import Path
from dagnet.assets import asset

ready = Barrier(2, timeout=5)

def wait(ctx, name):
    done = Event()
    with ctx.on_cancel(done.set):
        ready.wait()
        if ctx.vars.get("hold"):
            assert done.wait(8)
            Path(name).touch()
    return name

@asset(cancel_grace="2s")
def orders(ctx):
    return wait(ctx, "orders")

@asset()
def customers(ctx):
    return wait(ctx, "customers")
""")
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "build",
        "--json",
        "--concurrency",
        str(test_case.expected_size),
    ]
    built: subprocess.CompletedProcess[str] = subprocess.run(
        command, cwd=tmp_path, capture_output=True, text=True, timeout=15
    )
    assert built.returncode == 0, built.stderr
    assert set(json.loads(built.stdout)["assets"]) == {"orders", "customers"}
    project.write_text(
        project.read_text() + '[targets.dev.execution_limits]\nmax_duration = "2s"\n'
    )
    stopped: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "--vars", '{"hold":true}'],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        timeout=15,
    )
    assert stopped.returncode == 1, stopped.stderr
    assert "maximum duration 2s" in stopped.stderr
    assert (tmp_path / test_case.description).exists() and (
        tmp_path / "customers"
    ).exists()
