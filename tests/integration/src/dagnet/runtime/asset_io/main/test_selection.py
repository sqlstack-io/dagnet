"""The installed commands plan and execute the same selected project graph."""

import json
import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.parametrize(
    "test_case", [PayloadCase(verb, 2) for verb in ("build", "plan", "check")], ids=lambda case: case.description
)
def test_given_bare_selectors_when_parsing_then_suggest_explicit_selection_before_discovery(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    verb: str = test_case.description
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [str(Path(sys.executable).with_name("dgn")), verb, "orders", "--vars", "region=eu west", "items", "-s", "customers"],
        cwd=tmp_path, capture_output=True, text=True,
    )
    assert result.returncode == test_case.expected_size and not result.stdout
    assert result.stderr.strip() == f"dgn {verb}: error: selectors need --select. Run: dgn {verb} --select orders items --vars 'region=eu west' -s customers"
    assert not list(tmp_path.iterdir())


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 4)], ids=lambda case: case.description
)
def test_given_resource_requests_when_planning_then_only_selected_steps_need_capacity(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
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
    jobs: Path = tmp_path / "orchestration/jobs"
    jobs.mkdir(parents=True)
    (jobs / "daily.toml").write_text(
        'name="daily"\ndescription="Daily orders"\nselect="orders items customers"\n[settings]\nresources=["cpu=3@items"]\n'
    )
    selected: list[str] = [*command, "plan", "--select", "job:daily", "--json", "--resources", "gpu=1,memory=12Gi"]
    mixed: dict = json.loads(subprocess.check_output(selected))
    assert mixed["resources"]["orders"]["memory"] == "12Gi"
    assert mixed["resources"]["items"] == {"cpu": 3, "memory": "4Gi"}
    assert mixed["resource_overrides"]["items"]["skipped"][0]["reason"] == "asset does not request gpu"
    assert mixed["resource_overrides"]["customers"]["after"] is None
    (jobs / "items.toml").write_text('name="items"\ndescription="Orders only"\nselect="orders"\n')
    scoped: dict = json.loads(subprocess.check_output([*command, "plan", "--json", "--resources", "cpu=6@items"]))
    assert scoped["resources"]["orders"]["cpu"] == 6
    assert scoped["resources"]["items"]["cpu"] == 2
    (jobs / "items.toml").unlink()
    separate: dict = json.loads(subprocess.check_output([*selected, "--resources", "cpu=5,memory=8Gi@items"]))
    assert separate["resources"]["items"] == {"cpu": 5, "memory": "8Gi"}
    assert json.loads(subprocess.check_output([*selected, "--no-job-settings"]))["resources"]["items"] == plan["resources"]["items"]
    refused: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "build"], capture_output=True, text=True
    )
    assert refused.returncode != 0 and "requests resources" in refused.stderr
    assert not (tmp_path / "outputs").exists()
    assert "resources" not in json.loads(
        subprocess.check_output([*command, "plan", "--select", "customers", "--json"])
    )
    assert (
        "customers"
        in json.loads(
            subprocess.check_output([*command, "build", "--select", "customers", "--json"])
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
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text("""
default_target = "dev"
env_file = ".env"
[vars]
day = 1
region = "all"
source = "${ENV:ORDERS_SOURCE}"
[targets.dev]
artifact_store = "file://outputs"
[targets.dev.vars]
day = 2
region = "west"
nested = { values = ["$${ENV:ORDERS_SOURCE}", "from-${ENV:ORDERS_SOURCE}"] }
""")
    (tmp_path / ".env").write_text("ORDERS_SOURCE=local\nORDERS_REGION=east\n")
    (tmp_path / "dagnet_local.toml").write_text('[targets.dev.vars]\nmode = "test"\n')
    job: Path = jobs / "nightly_job.toml"
    job.write_text("""
name = "nightly_job"
description = "Order summary"
select = "tag:daily+"
[settings]
vars = { day = 3, region = "${ENV:ORDERS_REGION}" }
""")
    (nodes / "orders.py").write_text("""
from dagnet.assets import asset

@asset(tags=["daily"])
def orders(ctx):
    assert ctx.target == "dev" and ctx.target_config.artifact_store == "file://outputs"
    assert not hasattr(ctx.target_config, "vars")
    assert ctx.logger is ctx.log
    assert ctx.vars["nested"]["values"] == ["${ENV:ORDERS_SOURCE}", "from-local"]
    ctx.log.info(f"orders run {ctx.run_id}")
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
    groups: Path = jobs.parent / "job_groups"
    groups.mkdir()
    (jobs / "first_job.toml").write_text(
        'name="first_job"\ndescription="First"\nselect="orders+"\nexclude="summary"\n'
    )
    (jobs / "last_job.toml").write_text(
        'name="last_job"\ndescription="Last"\nselect="summary"\n'
    )
    (groups / "daily_job_group.toml").write_text(
        'name="daily_job_group"\ndescription="Daily"\njobs=["first_job", "last_job"]\n'
    )
    for selectors in (
        ["orders+"],
        ["job:nightly_job"],
        ["+summary"],
        ["nightly_job"],
        ["job:first_job", "summary"],
        ["first_job", "job:last_job"],
        ["daily_job_group"],
        ["job_group:daily_job_group"],
    ):
        plan: dict = json.loads(
            subprocess.check_output([*command, "plan", "--select", *selectors, "--json"])
        )
        assert plan["assets"] == expected
        assert len(plan["assets"]) == test_case.expected_size
    assert json.loads(
        subprocess.check_output(
            [*command, "plan", "--select", "daily_job_group", "--exclude", "first_job", "--json"]
        )
    )["assets"] == ["summary"]
    for flags, code in (
        (["job:missing"], "S007"),
        (["job:nightly_job", "--target", "missing"], "E001"),
    ):
        error: subprocess.CompletedProcess[str] = subprocess.run(
            [*command, "plan", "--select", *flags], text=True, capture_output=True
        )
        assert error.returncode == 1 and code in error.stderr
    for options in (["--concurrency", "2"], ["--fail-fast"]):
        error = subprocess.run(
            [*command, "plan", *options], text=True, capture_output=True
        )
        assert (
            error.returncode == 2
            and "C900" in error.stderr
            and options[0] in error.stderr
        )
    assert not (tmp_path / ".dagnet").exists() and not (tmp_path / "outputs").exists()
    for bad in ("missing", "--job", "--params", "--project"):
        rejected: subprocess.CompletedProcess[str] = subprocess.run(
            [*command, "build", bad], capture_output=True, text=True
        )
        assert rejected.returncode != 0 and bad in rejected.stderr
    build: list[str] = [
        *command,
        "build",
        "--select", "job:nightly_job",
        "--concurrency",
        "2",
        "--fail-fast",
        "--json",
    ]
    for flags, day, region in (
        ([], 3, "east"),
        (["--no-job-settings"], 2, "west"),
        (
            [
                "--vars",
                "day=6",
                "--vars",
                '{"day":7}',
                "--vars",
                "region=${ENV:ORDERS_SOURCE}",
            ],
            7,
            "local",
        ),
    ):
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [*build, *flags], capture_output=True, text=True, check=True
        )
        assert list(json.loads(result.stdout)["assets"]) == expected
        assert f"orders run {json.loads(result.stdout)['run_id']}" in result.stderr
        assert (
            f"'day': {day}" in result.stderr
            and f"'region': '{region}'" in result.stderr
        )
        assert (
            "'source': 'local'" in result.stderr and "'mode': 'test'" in result.stderr
        )
    missing: subprocess.CompletedProcess[str] = subprocess.run(
        [*build, "--vars", "region=${ENV:ORDERS_MISSING}"],
        capture_output=True,
        text=True,
    )
    assert (
        missing.returncode == 1
        and "P001" in missing.stderr
        and "ORDERS_MISSING" in missing.stderr
    )
    job.write_text(job.read_text() + "full_refresh = true\n")
    invalid: subprocess.CompletedProcess[str] = subprocess.run(
        build, capture_output=True, text=True
    )
    assert invalid.returncode == 1 and "full_refresh" in invalid.stderr
