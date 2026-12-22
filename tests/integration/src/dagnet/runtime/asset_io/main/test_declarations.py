"""Reject unsupported declarations before the first asset writes an output."""

import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import InvalidCase


@pytest.mark.parametrize(
    "test_case",
    [
        InvalidCase(
            "check",
            "@check(depends_on=orders)",
            "summary: @check is not supported by dgn build yet",
        ),
        InvalidCase(
            "discover",
            "@discover()",
            "summary: @discover is not supported by dgn build yet",
        ),
        InvalidCase(
            "factory",
            "@factory",
            "summary: @factory is not supported by dgn build yet",
        ),
        InvalidCase(
            "hook",
            "@hook()",
            "summary: @hook is not supported by dgn build yet",
        ),
        InvalidCase(
            "loader",
            "@loader()",
            "summary: @loader is not supported by dgn build yet",
        ),
        InvalidCase(
            "retry",
            "@asset(retry=RetryPolicy(max_attempts=2))",
            "summary: retry is not supported by dgn build yet",
        ),
        InvalidCase(
            "grace",
            '@asset(cancel_grace="2s")',
            "summary: cancel_grace is not supported by dgn build yet",
        ),
        InvalidCase(
            "targets",
            '@asset(targets=["dev"])',
            "summary: targets is not supported by dgn build yet",
        ),
        InvalidCase(
            "fan out",
            "@discover()\ndef items(): pass\n@asset(for_each=items)",
            "summary: for_each is not supported by dgn build yet",
        ),
        InvalidCase("duplicate", '@asset(name="orders")', "Duplicate asset: orders"),
    ],
    ids=lambda case: case.description,
)
def test_given_an_invalid_declaration_when_building_then_no_asset_runs(
    tmp_path: Path, test_case: InvalidCase
) -> None:
    (tmp_path / "dagnet.toml").write_text(
        '[targets.dev]\nartifact_store = "file://outputs"\n'
    )
    (tmp_path / "project.py").write_text(f"""
from pathlib import Path
from dagnet.assets import asset
from dagnet.checks import check
from dagnet.python_nodes.main.apply_discover import apply_discover as discover
from dagnet.python_nodes.main.apply_factory import apply_factory as factory
from dagnet.python_nodes.main.apply_hook import apply_hook as hook
from dagnet.python_nodes.main._apply_loader import apply_loader as loader
from dagnet.python_nodes.models import RetryPolicy

@asset(tags=["daily"], group="sales")
def orders(ctx):
    Path("ran").touch()
    return 1

{test_case.item}
def summary(ctx):
    return 2
""")
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [
            str(Path(sys.executable).with_name("dgn")),
            "build",
            "--target",
            "dev",
            "--json",
        ],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        timeout=15,
    )
    assert result.returncode == 1, result.stderr
    assert test_case.expected_error in result.stderr
    assert not result.stdout and not (tmp_path / "ran").exists()
