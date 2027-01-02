"""Distinguish static declarations from assets mapped over runtime results."""

import json
import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import InvalidCase, RuntimeItemsCase


@pytest.mark.parametrize(
    "test_case",
    [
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
            "@attached('__sqlbuild_hook__')",
            "summary: @hook is not supported by dgn build yet",
        ),
        InvalidCase(
            "loader",
            "@attached('__sqlbuild_loader__')",
            "summary: @loader is not supported by dgn build yet",
        ),
        InvalidCase(
            "targets",
            '@asset(targets=["missing"])',
            "summary: unknown target missing",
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
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text(
        '[targets.dev]\nartifact_store = "file://outputs"\n'
    )
    (tmp_path / "python/nodes").mkdir(parents=True)
    (tmp_path / "python/nodes/orders.py").write_text(f"""
from pathlib import Path
from dagnet.assets import asset
from dagnet.checks import check
from dagnet.python_nodes.main.apply_discover import apply_discover as discover
from dagnet.python_nodes.main.apply_factory import apply_factory as factory
from dagnet.python_nodes.main.attach_definition import attach_definition
from dagnet.python_nodes.models import RetryPolicy

def attached(attribute):
    return lambda fn: attach_definition(function=fn, attribute_name=attribute, definition=fn)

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


@pytest.mark.parametrize(
    "test_case",
    [RuntimeItemsCase("producer order", ("z", "a"), [9, 3]), RuntimeItemsCase("empty", (), [])],
    ids=lambda case: case.description,
)
def test_given_runtime_items_when_reusing_then_fan_in_reads_only_the_original_winners(
    tmp_path: Path, test_case: RuntimeItemsCase
) -> None:
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text('[targets.dev]\nartifact_store = "file://outputs"\n')
    (tmp_path / "python/nodes").mkdir(parents=True)
    (tmp_path / "python/nodes/orders.py").write_text(f"""
from dagnet.assets import asset
from dagnet.python_nodes.models import Discovered, Item
from pathlib import Path

@asset(cache=True)
def orders(ctx):
    return Discovered(items=tuple(Item(key, args={{'key': key}}) for key in {test_case.keys!r}), max_parallel=2)

@asset(for_each=orders, cache=True)
def counts(ctx, key):
    with Path('calls').open('a') as stream:
        stream.write(key)
    return {{'a': 3, 'z': 9}}[key]

@asset(depends_on=counts)
def summary(ctx):
    return ctx.result_of(counts).payload
""")
    (tmp_path / "calls").touch()
    builds: list[dict] = []
    for flags in ([], ["--reuse"], ["--select", "summary"]):
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [str(Path(sys.executable).with_name("dgn")), "build", "--target", "dev", "--json", *flags],
            cwd=tmp_path, capture_output=True, text=True, timeout=20,
        )
        assert result.returncode == 0, result.stderr
        assets: dict = json.loads(result.stdout)["assets"]
        builds.append(assets)
        output: Path = Path(assets["summary"]["uri"].removeprefix("file://"))
        assert json.loads((output / "value.json").read_text()) == test_case.expected_values
    assert builds[1]["counts"]["cached"]
    assert builds[0]["counts"]["uri"] == builds[1]["counts"]["uri"]
    assert set(builds[2]) == {"summary"}
    assert sorted((tmp_path / "calls").read_text()) == sorted(test_case.keys)


@pytest.mark.parametrize(
    "test_case", [RuntimeItemsCase("lost process", ("z", "a"), [9, 3])], ids=lambda case: case.description
)
def test_given_a_lost_build_when_rerunning_with_reuse_then_only_unfinished_items_execute(
    tmp_path: Path, test_case: RuntimeItemsCase
) -> None:
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text('[targets.dev]\nartifact_store = "file://outputs"\n')
    (tmp_path / "python/nodes").mkdir(parents=True)
    (tmp_path / "python/nodes/orders.py").write_text(f"""
import os
from pathlib import Path
from dagnet.assets import asset
from dagnet.python_nodes.models import Discovered, Item

@asset(cache=True)
def orders(ctx):
    return Discovered(items=tuple(Item(key, args={{'key': key}}) for key in {test_case.keys!r}), max_parallel=1)

@asset(for_each=orders, cache=True)
def counts(ctx, key):
    with Path('calls').open('a') as stream:
        stream.write(key)
    if key == 'a' and not Path('restart').exists():
        os._exit(77)
    return {{'a': 3, 'z': 9}}[key]

@asset(depends_on=counts)
def summary(ctx):
    return ctx.result_of(counts).payload
""")
    command: list[str] = [str(Path(sys.executable).with_name("dgn")), "build", "--target", "dev", "--json"]
    lost: subprocess.CompletedProcess = subprocess.run(command, cwd=tmp_path, capture_output=True, timeout=20)
    assert lost.returncode == 77, lost.stderr
    (tmp_path / "restart").touch()
    for _ in range(2):
        rerun: subprocess.CompletedProcess = subprocess.run([*command, "--reuse"], cwd=tmp_path, capture_output=True, timeout=20)
        assert rerun.returncode == 0, rerun.stderr
        output: Path = Path(json.loads(rerun.stdout)["assets"]["summary"]["uri"].removeprefix("file://"))
        assert json.loads((output / "value.json").read_text()) == test_case.expected_values
    assert (tmp_path / "calls").read_text() == "zaa"
