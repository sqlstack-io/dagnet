"""Exercise the native command table through both installed entry points."""

import json
import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import SelectionCase


@pytest.mark.parametrize(
    "test_case",
    [
        SelectionCase("downstream", ("orders+",), ("orders", "summary")),
        SelectionCase("tag and upstream", ("-s", "+tag:report"), ("orders", "summary")),
        SelectionCase(
            "union minus",
            ("warehouse", "--select", "orders+", "--exclude", "summary"),
            ("orders", "warehouse"),
        ),
        SelectionCase(
            "selector file",
            ("orders", "--select-file", "more.txt"),
            ("orders", "warehouse"),
        ),
        SelectionCase("job", ("--job", "nightly"), ("orders", "summary"), 7),
        SelectionCase(
            "ignore job settings",
            ("job:nightly", "--no-job-settings"),
            ("orders", "summary"),
        ),
        SelectionCase(
            "override",
            ("--job", "nightly", "--params", '{"quantity": 5}'),
            ("orders", "summary"),
            5,
        ),
        SelectionCase("all", (), ("orders", "warehouse", "summary")),
    ],
    ids=lambda case: case.description,
)
def test_given_asset_selection_when_planning_then_only_build_executes_in_plan_order(
    tmp_path: Path, test_case: SelectionCase
) -> None:
    (tmp_path / "dagnet.toml").write_text(
        '[targets.dev]\nartifact_store="file://outputs"\n'
    )
    (tmp_path / "more.txt").write_text("# additional assets\n\n  warehouse \n")
    jobs: Path = tmp_path / "orchestration/jobs"
    jobs.mkdir(parents=True)
    (jobs / "nightly.toml").write_text(
        'select="orders+"\n[settings.params]\nquantity=7\n'
    )
    (tmp_path / "project.py").write_text("""
from dagnet import asset
from pathlib import Path

def record(name):
    with Path("executed").open("a") as log:
        print(name, file=log)
    return 1

@asset()
def orders(ctx):
    print("quantity", ctx.params.get("quantity", 1))
    return record("orders")

@asset(depends_on=orders, tags=["report"])
def summary(ctx, orders):
    return record("summary")

@asset()
def warehouse(ctx):
    return record("warehouse")
""")
    cli: Path = Path(sys.executable).with_name("dgn")
    flags: list[str] = [*test_case.args, "--target", "dev", "--json"]
    preview: subprocess.CompletedProcess = subprocess.run(
        [cli, "plan", *flags], cwd=tmp_path, capture_output=True, text=True
    )
    assert preview.returncode == 0, preview.stderr
    assert tuple(json.loads(preview.stdout)["assets"]) == test_case.expected_values
    assert not (tmp_path / "executed").exists()
    assert not (tmp_path / ".dagnet").exists()
    result: subprocess.CompletedProcess = subprocess.run(
        [cli, "build", *flags], cwd=tmp_path, capture_output=True, text=True
    )
    assert result.returncode == 0, result.stderr
    assert tuple(json.loads(result.stdout)["assets"]) == test_case.expected_values
    assert tuple((tmp_path / "executed").read_text().splitlines()) == test_case.expected_values
    assert f"quantity {test_case.expected_quantity}" in result.stderr


@pytest.mark.parametrize(
    "test_case",
    [
        SelectionCase("unknown", ("missing",), ("missing",)),
        SelectionCase("blank", ("--select", ""), ("Empty asset selector",)),
        SelectionCase("blank exclusion", ("--exclude", "  "), ("Empty asset selector",)),
        SelectionCase("empty file", ("--select-file", "empty.txt"), ("Empty selector file",)),
        SelectionCase("bad file", ("--select-file", "missing.txt"), ("missing.txt",)),
        SelectionCase("unknown exclusion", ("--exclude", "obsolete"), ("obsolete",)),
    ],
    ids=lambda case: case.description,
)
def test_given_invalid_selection_when_building_then_fail_before_execution(
    tmp_path: Path, test_case: SelectionCase
) -> None:
    (tmp_path / "empty.txt").write_text("# none\n")
    (tmp_path / "dagnet.toml").write_text(
        '[targets.dev]\nartifact_store="file://outputs"\n'
    )
    (tmp_path / "project.py").write_text(
        "from dagnet import asset\n@asset()\ndef orders(ctx): return 1\n"
    )
    cli: Path = Path(sys.executable).with_name("dgn")
    result: subprocess.CompletedProcess = subprocess.run(
        [cli, "build", *test_case.args, "--target", "dev", "--json"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
    )
    assert result.returncode == 1
    assert test_case.expected_values[0] in result.stderr
    assert not result.stdout
    assert not (tmp_path / "outputs").exists()
