"""Check that the native graph holds the right nodes after skips and failures."""

import json
import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 2)], ids=lambda case: case.description
)
def test_given_a_skipped_branch_when_joining_then_only_soft_skips_allow_a_successful_sibling(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text("""
default_target = "dev"
[targets.dev]
artifact_store = "file://outputs"
[targets.other]
artifact_store = "file://other"
""")
    (nodes / "orders.py").write_text("""
from dagnet.assets import asset
from dagnet.checks import check
from dagnet.retries import RetryPolicy
attempts = 0

@asset(retry=RetryPolicy(max_attempts=2, initial_delay_seconds=0, retry_on=ValueError))
def orders(ctx):
    print("order attempt")
    marker = ctx.scratch_dir("orders") / "seen"
    global attempts
    attempts += 1
    assert not marker.exists(), "stale output from failed attempt"
    if attempts == 1 or ctx.vars.get("broken"):
        marker.touch()
        raise ValueError("retry")
    return 42

@asset()
def empty(ctx):
    if ctx.vars.get("seed"):
        return 7
    return ctx.skip(reason="no orders", metadata={"count": 0})

@asset(depends_on=empty)
def alone(ctx):
    raise AssertionError("all soft")

@asset(depends_on=[orders, empty])
def joined(ctx):
    assert ctx.result_of(empty).payload == 7
    return ctx.result_of(orders).payload

@asset(targets=["other"])
def elsewhere(ctx):
    raise AssertionError("wrong target")

@asset(depends_on=[orders, elsewhere])
def blocked(ctx):
    raise AssertionError("hard skip")

@check(depends_on=blocked)
def held(ctx):
    return False

@check(depends_on=joined)
def counted(ctx):
    return ctx.result_of(joined).payload == 42
""")
    command: list[str] = [str(Path(sys.executable).with_name("dgn")), "build", "--json"]
    subprocess.run(
        [*command, "--select", "empty", "--vars", '{"seed":true}'],
        cwd=tmp_path,
        check=True,
    )
    result: subprocess.CompletedProcess[str] = subprocess.run(
        command, cwd=tmp_path, capture_output=True, text=True
    )
    assert result.returncode == 0, result.stderr
    assert result.stderr.count("order attempt") == test_case.expected_size
    report: dict = json.loads(result.stdout)
    assert report["assets"]["empty"]["metadata"] == {"count": 0}
    assert report["assets"]["alone"]["skip_mode"] == "soft"
    assert (
        report["assets"]["blocked"]["skip_reason"] == "upstream elsewhere was not run"
    )
    assert report["checks"]["held"]["status"] == "warn"
    assert report["checks"]["counted"]["status"] == "pass"
    broken: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "--vars", '{"broken":true}'],
        cwd=tmp_path,
        capture_output=True,
        text=True,
    )
    assert (
        broken.returncode == 1
        and broken.stderr.count("order attempt") == test_case.expected_size
    )
    failed: dict = json.loads(broken.stdout)
    assert failed["assets"][test_case.description]["status"] == "failed"
    assert failed["assets"]["joined"]["skip_reason"] == "upstream orders failed"
    assert failed["checks"]["counted"]["status"] == "fail"
    stopped: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "--vars", '{"broken":true}', "--fail-fast"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
    )
    assert stopped.returncode == 1, stopped.stderr
    assert json.loads(stopped.stdout)["assets"]["joined"]["status"] == "skipped"
