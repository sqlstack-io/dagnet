"""Exercise a pool and interrupt its workers through the installed command."""

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.skipif(os.name != "posix", reason="Requires POSIX SIGTERM delivery")
@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 143)], ids=lambda case: case.description
)
def test_given_a_running_asset_when_terminated_then_it_stops_before_publishing(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text(
        'default_target="dev"\n[targets.dev]\nartifact_store="file://outputs"\n'
    )
    (nodes / "orders.py").write_text("""
import os
import signal
from threading import Event
from pathlib import Path
from dagnet.assets import asset

@asset()
def orders(ctx):
    done = Event()
    with ctx.on_cancel(done.set):
        os.kill(os.getpid(), signal.SIGTERM)
        assert done.wait(5)
        Path("stopped").touch()
    return 42
""")
    stopped: subprocess.CompletedProcess[str] = subprocess.run(
        [str(Path(sys.executable).with_name("dgn")), "build", "--select", test_case.description],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        timeout=12,
    )
    assert stopped.returncode == test_case.expected_size, stopped.stderr
    assert (tmp_path / "stopped").exists()
    assert not list((tmp_path / "outputs").rglob("_manifest.json"))


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 2)], ids=lambda case: case.description
)
def test_given_a_parallel_build_when_the_target_deadline_expires_then_both_callbacks_run(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    project: Path = tmp_path / "dagnet_project.toml"
    project.write_text("""
default_target = "dev"
[settings]
cancel_grace = "7s"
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
    expected = 2 if name == "orders" else 3 if ctx.vars.get("hold") else 7
    assert ctx.cancel_scope.grace_seconds == expected, ctx.cancel_scope.grace_seconds
    done = Event()
    with ctx.on_cancel(done.set):
        ready.wait()
        if ctx.vars.get("hold"):
            assert done.wait(8)
            Path(name).touch()
    return name

@asset(cancel_grace="2s")
def orders(ctx):
    ctx.log.info("loading orders password=example_private")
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
    capture: Path = next((tmp_path / "logs").glob("*/*/metadata.json"))
    assert (
        json.loads(capture.read_text())["run_id"] == json.loads(built.stdout)["run_id"]
    )
    assert json.loads(capture.with_name("stdout.log").read_text()) == json.loads(
        built.stdout
    )
    diagnostics: str = capture.with_name("diagnostics.jsonl").read_text()
    assert (
        "loading orders" in diagnostics
        and "example_private" not in diagnostics + built.stderr
    )
    project.write_text(
        project.read_text() + '[targets.dev.execution_limits]\nmax_duration = "2s"\ncancel_grace = "3s"\n'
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
