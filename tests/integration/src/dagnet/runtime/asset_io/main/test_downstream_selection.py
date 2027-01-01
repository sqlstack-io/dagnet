"""A build that selects an asset without its upstream asset reads the upstream's latest result, as SQLBuild does."""

import json
import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import (
    DownstreamCase,
)


@pytest.mark.parametrize(
    "test_case",
    [
        DownstreamCase(
            description="summary alone",
            expected_first_error="Upstream asset 'orders' has no successful result to read. Build it first with 'dgn build --select orders', or build both with 'dgn build --select +summary'.",
            expected_summary=8,
            expected_orders_runs=1,
        )
    ],
    ids=lambda case: case.description,
)
def test_given_an_asset_selected_without_its_upstream_when_building_then_it_reads_the_upstreams_latest_result(
    tmp_path: Path, test_case: DownstreamCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text(
        'default_target = "dev"\n[targets.dev]\nartifact_store = "file://outputs"\n'
    )
    (nodes / "orders.py").write_text(f"""
from pathlib import Path

from dagnet.assets import asset
from dagnet.checks import check

@asset()
def orders(ctx):
    runs = Path({str(tmp_path / "orders_runs")!r})
    runs.write_text(runs.read_text() + "x" if runs.exists() else "x")
    return ctx.result(payload=7)

@asset(depends_on=orders)
def summary(ctx):
    total = ctx.result_of(orders).payload + 1
    print(f"summary total {{total}}", flush=True)
    return total

@check(depends_on=orders)
def counted(ctx):
    return ctx.result_of(orders).payload == 7

@asset()
def products(ctx):
    Path({str(tmp_path / "products_started")!r}).touch()
    return 3
""")
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "--project-dir",
        str(tmp_path),
        "build",
        "--select",
    ]
    first: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "products", "summary", "--json"], capture_output=True, text=True
    )
    unread_check: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "products", "counted", "--json"], capture_output=True, text=True
    )
    assert not (tmp_path / "products_started").exists(), test_case.description
    subprocess.run([*command, "orders", "--json"], capture_output=True, check=True)
    rebuilt: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "summary", "counted", "--json"],
        capture_output=True,
        text=True,
        check=True,
    )
    second: dict = json.loads(rebuilt.stdout)
    assert (
        first.returncode,
        test_case.expected_first_error in first.stdout + first.stderr,
        test_case.expected_first_error.replace("+summary", "orders counted")
        in unread_check.stdout + unread_check.stderr,
        list(second["assets"]),
        f"summary total {test_case.expected_summary}"
        in rebuilt.stderr + rebuilt.stdout,
        second["checks"]["counted"]["status"],
        (tmp_path / "orders_runs").read_text(),
    ) == (
        1,
        True,
        True,
        ["summary"],
        True,
        "pass",
        "x" * test_case.expected_orders_runs,
    ), (first.stdout, first.stderr, unread_check.stdout, second)
