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
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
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
        [*command, "-s", "asset:orders"], cwd=tmp_path, capture_output=True, text=True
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
    alone: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "-s", "check:counted"], cwd=tmp_path, capture_output=True, text=True
    )
    report: dict = json.loads(alone.stdout)
    assert (
        alone.returncode,
        report["assets"],
        report["checks"]["counted"]["status"],
    ) == (
        int(test_case.expected_status == "fail"),
        {},
        test_case.expected_status,
    ), "the check alone reads the latest orders result, as SQLBuild's does"


@pytest.mark.parametrize(
    "test_case",
    [CheckCase("check:counted", "17", "pass"), CheckCase("tag:daily", "19", "fail")],
    ids=lambda case: case.description,
)
def test_given_a_committed_asset_when_checking_then_only_the_selected_check_runs(
    tmp_path: Path, test_case: CheckCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text(
        'name="orders"\ndefault_target="local"\n[targets.local]\nartifact_store="file://outputs"\n'
    )
    (nodes / "orders.py").write_text("""
from pathlib import Path
from dagnet.assets import asset
from dagnet.checks import check

@asset()
def orders(ctx):
    Path("built").touch(exist_ok=False)
    return 17

@check(depends_on=orders, tags=["daily"])
def counted(ctx):
    return ctx.result_of(orders).payload == ctx.vars["expected"]

@check(depends_on=orders)
def other(ctx):
    raise AssertionError("unselected check ran")
""")
    cli: str = str(Path(sys.executable).with_name("dgn"))
    graph: dict = json.loads(
        subprocess.check_output([cli, "dag", "--json"], cwd=tmp_path)
    )
    assert graph["project_name"] == "orders"
    assert graph["edges"] == [
        {"from_id": "asset:orders", "to_id": "check:counted"},
        {"from_id": "asset:orders", "to_id": "check:other"},
    ]
    assert graph["checks"][0]["checked_asset_ids"] == ["asset:orders"]
    assert not (tmp_path / "built").exists()
    subprocess.run([cli, "build", "--no-audits"], cwd=tmp_path, check=True)
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [
            cli,
            "check",
            "--select",
            test_case.description,
            "--json",
            "--json-output",
            "report.json",
            "--vars",
            '{"expected":' + test_case.item + "}",
        ],
        cwd=tmp_path,
        capture_output=True,
        text=True,
    )
    assert result.returncode == int(test_case.expected_status == "fail"), result.stderr
    report: dict = json.loads(result.stdout)
    assert report == json.loads((tmp_path / "report.json").read_text())
    assert list(report) == ["counted"]
    assert report["counted"]["status"] == test_case.expected_status
    rejected: subprocess.CompletedProcess[str] = subprocess.run(
        [cli, "check", "--select", "+counted"], cwd=tmp_path, capture_output=True, text=True
    )
    assert rejected.returncode == 1 and "C681" in rejected.stderr
