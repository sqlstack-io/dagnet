"""Exercise check discovery, selection and exit status through the installed command."""

import json
import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import CheckCase


@pytest.mark.parametrize(
    "test_case",
    [
        CheckCase("boolean", "count == 17", "pass"),
        CheckCase("failure", "False", "fail"),
        CheckCase("explicit warning", 'ctx.warn(message="low")', "warn"),
        CheckCase("default warning", 'ctx.fail(message="low")', "warn", "warn"),
        CheckCase("invalid return", "None", "fail", "warn"),
    ],
    ids=lambda case: case.description,
)
def test_given_a_selected_asset_when_building_then_its_check_controls_the_exit_status(
    tmp_path: Path, test_case: CheckCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    (tmp_path / "dagnet_project.toml").write_text(
        'default_target="local"\n[targets.local]\nartifact_store="file://outputs"\n'
    )
    (nodes / "orders.py").write_text(f'''
from dagnet.assets import asset
from dagnet.checks import check, CheckContext

@asset()
def orders(ctx):
    return 17

@check(depends_on=orders, severity="{test_case.severity}")
def counted(ctx: CheckContext):
    count = ctx.result_of(orders).payload
    return {test_case.item}
''')
    command: list[str] = [str(Path(sys.executable).with_name("dgn")), "build", "--json"]
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "asset:orders"], cwd=tmp_path, capture_output=True, text=True
    )
    assert result.returncode == int(test_case.expected_status == "fail"), result.stderr
    assert (
        json.loads(result.stdout)["checks"]["counted"]["status"]
        == test_case.expected_status
    )
    for flags in (["--no-audits"], ["--exclude", "check:counted"]):
        report: dict = json.loads(
            subprocess.check_output([*command, *flags], cwd=tmp_path)
        )
        assert not report["checks"] and "orders" in report["assets"]
    rejected: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "check:counted"], cwd=tmp_path, capture_output=True, text=True
    )
    assert (
        rejected.returncode == 1
        and "orders" in rejected.stderr
        and "counted" in rejected.stderr
    )
