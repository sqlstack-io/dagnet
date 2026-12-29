"""The installed commands plan and execute the same selected project graph."""

import json
import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 4)], ids=lambda case: case.description
)
def test_given_resource_requests_when_planning_then_only_selected_steps_need_capacity(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    project: Path = tmp_path / "dagnet_project.toml"
    config: str = (
        'default_target = "dev"\n[targets.dev]\nartifact_store = "file://outputs"\n'
    )
    project.write_text(config)
    (nodes / "orders.py").write_text("""
from dagnet.assets import Resources, asset

@asset(resources="small_gpu")
def orders(ctx):
    return 1

@asset(resources=Resources(cpu=2, memory="4Gi"))
def items(ctx):
    return 2

@asset()
def customers(ctx):
    return 3
""")
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "--project-dir",
        str(tmp_path),
    ]
    missing: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "plan"], capture_output=True, text=True
    )
    assert (
        missing.returncode != 0
        and "Unknown resource profile for orders: small_gpu" in missing.stderr
    )
    project.write_text(
        config
        + '[resource_profiles.small_gpu]\ncpu = 4\ngpu = 0.5\ngpu_memory = "8Gi"\n'
    )
    plan: dict = json.loads(subprocess.check_output([*command, "plan", "--json"]))
    assert plan["resources"] == {
        test_case.description: {
            "cpu": test_case.expected_size,
            "gpu": 0.5,
            "gpu_memory": "8Gi",
        },
        "items": {"cpu": 2, "memory": "4Gi"},
    }
    refused: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "build"], capture_output=True, text=True
    )
    assert refused.returncode != 0 and "requests resources" in refused.stderr
    assert not (tmp_path / "outputs").exists()
    assert "resources" not in json.loads(
        subprocess.check_output([*command, "plan", "customers", "--json"])
    )
    assert (
        "customers"
        in json.loads(
            subprocess.check_output([*command, "build", "customers", "--json"])
        )["assets"]
    )


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 2)], ids=lambda case: case.description
)
def test_given_a_job_when_planning_then_building_then_only_selected_nodes_run(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    jobs: Path = tmp_path / "orchestration/jobs"
    nodes.mkdir(parents=True)
    jobs.mkdir(parents=True)
    (tmp_path / "dagnet_project.toml").write_text("""
default_target = "dev"
[vars]
day = 1
region = "all"
source = "local"
[targets.dev]
artifact_store = "file://outputs"
[targets.dev.vars]
day = 2
region = "west"
""")
    (tmp_path / "dagnet_local.toml").write_text('[targets.dev.vars]\nmode = "test"\n')
    job: Path = jobs / "nightly_job.toml"
    job.write_text("""
name = "nightly_job"
description = "Order summary"
select = "tag:daily+"
[settings]
vars = { day = 3, region = "east" }
""")
    (nodes / "orders.py").write_text("""
from dagnet.assets import asset

@asset(tags=["daily"])
def orders(ctx):
    print(ctx.vars)
    return ctx.result(payload=ctx.vars["day"], metadata={"count": 42}, materialized=True)

@asset()
def excluded(ctx):
    raise AssertionError("unselected")
""")
    (nodes / "summary.py").write_text("""
from dagnet.assets import asset
from python.nodes.orders import orders

@asset(depends_on=orders)
def summary(ctx):
    current = ctx.result_of(orders)
    assert current.metadata == {"count": 42} and current.materialized
    assert current.status == "success" and current.ts.tzinfo
    history = ctx.results_of(orders, limit=2)
    assert history[0] is current
    if current.payload == 7:
        assert [item.payload for item in history] == [7, 2]
    return current.payload + 1
""")
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "--project-dir",
        str(tmp_path),
    ]
    expected: list[str] = [test_case.description, "summary"]
    for selector in ("orders+", "job:nightly_job", "+summary"):
        plan: dict = json.loads(
            subprocess.check_output([*command, "plan", selector, "--json"])
        )
        assert plan["assets"] == expected
        assert len(plan["assets"]) == test_case.expected_size
    assert not (tmp_path / ".dagnet").exists() and not (tmp_path / "outputs").exists()
    for bad in ("missing", "--job", "--params", "--project"):
        rejected: subprocess.CompletedProcess[str] = subprocess.run(
            [*command, "build", bad], capture_output=True, text=True
        )
        assert rejected.returncode != 0 and bad in rejected.stderr
    build: list[str] = [*command, "build", "job:nightly_job", "--json"]
    for flags, day, region in (
        ([], 3, "east"),
        (["--no-job-settings"], 2, "west"),
        (["--vars", "day=6", "--vars", '{"day":7}'], 7, "east"),
    ):
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [*build, *flags], capture_output=True, text=True, check=True
        )
        assert list(json.loads(result.stdout)["assets"]) == expected
        assert (
            f"'day': {day}" in result.stderr
            and f"'region': '{region}'" in result.stderr
        )
        assert (
            "'source': 'local'" in result.stderr and "'mode': 'test'" in result.stderr
        )
    job.write_text(job.read_text() + "full_refresh = true\n")
    invalid: subprocess.CompletedProcess[str] = subprocess.run(
        build, capture_output=True, text=True
    )
    assert invalid.returncode == 1 and "full_refresh" in invalid.stderr
