"""Exercise discovery, planning and execution across the fixture host process boundary."""

import json
import os
import select
import signal
import subprocess
from pathlib import Path

import pytest

from tests.e2e.src.dagnet.engine._test_types import BuildCase

_PROJECT: str = """
import sys
from pathlib import Path

def asset(function):
    function.kind = "asset"
    return function

def check(*, depends_on):
    def decorate(function):
        function.kind = "check"
        function.depends_on = depends_on
        return function
    return decorate

def provider():
    Path("opened").touch()
    return [3, 7]

@asset
def orders(rows):
    print("reading orders", file=sys.stderr, flush=True)
    return sum(rows)

@asset
def returns(rows):
    return min(rows)

@check(depends_on=[orders, returns])
def balance(rows, total, refunds):
    return total - refunds == 7

@check(depends_on=[balance])
def publish(rows, valid):
    Path("published").touch(exist_ok=False)
    return valid
"""


_BLOCKED: str = _PROJECT.replace(
    "return sum(rows)",
    """import time
    deadline = time.monotonic() + 10
    while not Path("release").exists():
        if time.monotonic() > deadline:
            raise TimeoutError("no release")
        time.sleep(0.01)
    print("finished orders", file=sys.stderr, flush=True)
    return sum(rows)""",
)


@pytest.mark.parametrize(
    "test_case",
    [
        BuildCase(
            "both parents",
            ("3, 7", "3, 7"),
            "reading orders",
            0,
            '{"orders": 10, "returns": 3, "balance": true, "publish": true}',
        ),
        BuildCase("failed check", ("3, 7", "3, 8"), "check failed: balance"),
        BuildCase(
            "failed asset",
            ("return sum(rows)", "raise ValueError('orders rejected')"),
            "orders rejected",
        ),
        BuildCase(
            "failed provider",
            ("return [3, 7]", "raise RuntimeError('provider unavailable')"),
            "provider unavailable",
        ),
        BuildCase("non-boolean check", ("total - refunds == 7", "1"), "check failed: balance"),
    ],
    ids=lambda case: case.description,
)
def test_given_a_graph_when_built_then_only_success_reaches_the_last_node(
    tmp_path: Path,
    test_case: BuildCase,
) -> None:
    (tmp_path / "project.py").write_text(_PROJECT.replace(*test_case.change))
    plan: subprocess.CompletedProcess[str] = subprocess.run(
        [os.environ["DAGNET_FIXTURE_HOST"], "plan"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=True,
        timeout=15,
    )
    assert not (tmp_path / "opened").exists()
    assert dict(json.loads(plan.stdout)["upstream"]) == {
        "orders": [],
        "returns": [],
        "balance": ["orders", "returns"],
        "publish": ["balance"],
    }
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [os.environ["DAGNET_FIXTURE_HOST"], "build"], cwd=tmp_path, capture_output=True, text=True, timeout=15
    )
    assert (tmp_path / "opened").exists(), result.stderr
    assert (tmp_path / "published").exists() == (test_case.expected_exit == 0), result.stderr
    assert result.returncode == test_case.expected_exit, result.stderr
    assert json.loads(result.stdout or "null") == json.loads(test_case.expected_output or "null")
    assert bool(result.stdout) == bool(test_case.expected_output)
    assert test_case.expected_message in result.stderr
    assert ("asset build failed" in result.stderr) == bool(test_case.expected_exit)


@pytest.mark.parametrize(
    "test_case",
    [
        BuildCase("cycle", ("[balance]", "[publish]"), 'cycle: ["publish"]'),
        BuildCase("missing parent", ("[balance]", "[missing]"), "unknown dependency: missing"),
        BuildCase("duplicate", ("def returns", "def orders"), "duplicate node: orders"),
    ],
    ids=lambda case: case.description,
)
def test_given_invalid_edges_when_building_then_discovery_fails_before_import(
    tmp_path: Path,
    test_case: BuildCase,
) -> None:
    (tmp_path / "project.py").write_text(
        'raise RuntimeError("imported project")\n' + _PROJECT.replace(*test_case.change)
    )
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [os.environ["DAGNET_FIXTURE_HOST"], "build"], cwd=tmp_path, capture_output=True, text=True, timeout=15
    )
    assert result.returncode == 1
    assert result.stdout == ""
    assert result.stderr == f"Error: {json.dumps(test_case.expected_message)}\n"


@pytest.mark.parametrize(
    "test_case",
    [BuildCase("live output", ("3, 7", "3, 7"), "finished orders", 0)],
    ids=lambda case: case.description,
)
def test_given_a_blocked_node_when_logging_then_the_first_line_arrives_before_release(
    tmp_path: Path, test_case: BuildCase
) -> None:
    (tmp_path / "project.py").write_text(_BLOCKED)
    with subprocess.Popen(
        [os.environ["DAGNET_FIXTURE_HOST"], "build"],
        cwd=tmp_path,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    ) as process:
        assert process.stderr is not None
        assert select.select([process.stderr], [], [], 5)[0]
        assert process.stderr.readline() == "reading orders\n"
        assert process.poll() is None
        (tmp_path / "release").touch()
        stdout, stderr = process.communicate(timeout=10)
    assert process.returncode == test_case.expected_exit, stderr
    assert test_case.expected_message in stderr
    assert json.loads(stdout)["publish"] is True


@pytest.mark.parametrize(
    "test_case",
    [BuildCase("interrupt", ("3, 7", "3, 7"), "KeyboardInterrupt")],
    ids=lambda case: case.description,
)
def test_given_a_busy_build_when_interrupted_then_stdout_stays_clean_and_retry_succeeds(
    tmp_path: Path, test_case: BuildCase
) -> None:
    (tmp_path / "project.py").write_text(_BLOCKED)
    with subprocess.Popen(
        [os.environ["DAGNET_FIXTURE_HOST"], "build"],
        cwd=tmp_path,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        start_new_session=True,
    ) as process:
        assert process.stderr is not None
        assert select.select([process.stderr], [], [], 5)[0]
        assert process.stderr.readline() == "reading orders\n"
        os.killpg(process.pid, signal.SIGINT)
        stdout, stderr = process.communicate(timeout=5)
    assert process.returncode == -signal.SIGINT
    assert stdout == ""
    assert test_case.expected_message in stderr
    assert not (tmp_path / "published").exists()
    (tmp_path / "release").touch()
    retry: subprocess.CompletedProcess[str] = subprocess.run(
        [os.environ["DAGNET_FIXTURE_HOST"], "build"],
        cwd=tmp_path,
        text=True,
        capture_output=True,
        check=True,
        timeout=10,
    )
    assert json.loads(retry.stdout)["publish"] is True
