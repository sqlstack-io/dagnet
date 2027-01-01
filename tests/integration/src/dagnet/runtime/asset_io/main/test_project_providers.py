"""Exercise discovery, environment selection and lazy setup with the installed command."""

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest

from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.parametrize(
    "test_case", [PayloadCase("catalog", 2)], ids=lambda case: case.description
)
def test_given_a_shared_provider_when_building_then_one_session_serves_both_assets(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    providers: Path = tmp_path / "python/providers/catalog"
    nodes.mkdir(parents=True)
    providers.mkdir(parents=True)
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text("""
default_target = "dev"
env_file = "unused.env"
[targets.dev]
env_file = "catalog.env"
artifact_store = "file://outputs"
""")
    (tmp_path / "order_helpers.py").write_text("size = 7\n")
    config: Path = tmp_path / "catalog.env"
    config.write_text("CATALOG_BATCH_SIZE=3\nCATALOG_BATCH_SIZE=7\n")
    (providers / "provider.py").write_text("""
from dagnet.providers import Provider

class Catalog(Provider):
    catalog_batch_size: int

    def setup(self, ctx):
        assert ctx.target_config.artifact_store == "file://outputs"
        print("setup catalog")

    def teardown(self):
        print("close catalog")

class Other(Provider):
    def setup(self, ctx):
        raise AssertionError("unused provider")
""")
    (nodes / "products.py").write_text("""
from dagnet.assets import asset
from python.providers.catalog.provider import Catalog

@asset()
def products(ctx, catalog: Catalog):
    import order_helpers
    assert order_helpers.size == catalog.catalog_batch_size
    assert ctx.providers.catalog is catalog
    assert catalog.catalog_batch_size == 7
    return catalog.catalog_batch_size

@asset(depends_on=products)
def summary(ctx, catalog):
    return ctx.result_of(products).payload * catalog.catalog_batch_size
""")
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "--project-dir",
        str(tmp_path),
    ]
    plan: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "plan"], capture_output=True, text=True, check=True
    )
    assert "setup catalog" not in plan.stderr
    result: subprocess.CompletedProcess[str] = subprocess.run(
        [*command, "build", "--json"], capture_output=True, text=True, check=True
    )
    assert len(json.loads(result.stdout)["assets"]) == test_case.expected_size
    assert (
        result.stderr.count("setup catalog")
        == result.stderr.count("close catalog")
        == 1
    )
    for invalid in (
        "CATALOG_BATCH_SIZE=not-an-integer",
        "invalid line with private value",
    ):
        config.write_text(invalid)
        rejected: subprocess.CompletedProcess[str] = subprocess.run(
            [*command, "build"], capture_output=True, text=True
        )
        assert rejected.returncode == 1 and "catalog" in rejected.stderr
        assert (
            "not-an-integer" not in rejected.stderr
            and "private value" not in rejected.stderr
        )


@pytest.mark.parametrize(
    "test_case", [PayloadCase("masked settings", 2)], ids=lambda case: case.description
)
def test_given_a_secret_setting_when_rebuilding_then_the_asset_runs_without_exposing_it(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    (tmp_path / "python/providers").mkdir(parents=True)
    (tmp_path / "python/nodes").mkdir()
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text(
        '[targets.dev]\nartifact_store = "file://outputs"\nenv_file = "catalog.env"\n'
    )
    (tmp_path / "python/providers/catalog.py").write_text("""
from dagnet.providers import Provider
from pydantic import SecretStr

class Catalog(Provider):
    catalog_token: SecretStr
""")
    (tmp_path / "python/nodes/orders.py").write_text("""
from dagnet.assets import asset

@asset(cache=True)
def orders(ctx, catalog):
    return len(catalog.catalog_token.get_secret_value())
""")
    for index in range(test_case.expected_size):
        secret: str = f"synthetic-value-{index}"
        (tmp_path / "catalog.env").write_text(f"CATALOG_TOKEN={secret}\n")
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [str(Path(sys.executable).with_name("dgn")), "build", "--target", "dev", "--json", "--reuse"],
            cwd=tmp_path, capture_output=True, text=True, check=True,
        )
        assert secret not in result.stderr + result.stdout
        assert not json.loads(result.stdout)["assets"]["orders"]["cached"]


@pytest.mark.parametrize(
    "test_case", [PayloadCase("explicit default", 3)], ids=lambda case: case.description
)
def test_given_a_provider_default_when_set_or_invalid_then_reuse_respects_asset_boundaries(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    (tmp_path / "python/providers").mkdir(parents=True)
    (tmp_path / "python/nodes").mkdir()
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text(
        '[targets.dev]\nartifact_store = "file://outputs"\nenv_file = "catalog.env"\n'
    )
    (tmp_path / "python/providers/catalog.py").write_text("""
from dagnet.providers import Provider

class Catalog(Provider):
    catalog_size: int = 3
""")
    (tmp_path / "python/nodes/orders.py").write_text("""
from dagnet.assets import asset

@asset(cache=True)
def orders(ctx, catalog):
    print('settings', catalog.model_dump(exclude_unset=True))
    return catalog.catalog_size

@asset(cache=False)
def products(ctx):
    print('built products')
    return 1
""")
    for setting, expected in (
        ("", "settings {}"),
        (f"CATALOG_SIZE={test_case.expected_size}", "settings {'catalog_size': 3}"),
        ("CATALOG_SIZE=invalid", "orders failed"),
    ):
        (tmp_path / "catalog.env").write_text(setting)
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [str(Path(sys.executable).with_name("dgn")), "build", "--target", "dev", "--reuse"],
            cwd=tmp_path, capture_output=True, text=True,
        )
        assert result.returncode == int(expected == "orders failed")
        assert expected in result.stderr and "built products" in result.stderr


@pytest.mark.parametrize(
    "test_case", [PayloadCase("nested order", 2)], ids=lambda case: case.description
)
def test_given_a_provider_mapping_when_reordered_then_warm_and_uncached_readers_agree(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    (tmp_path / "python/providers").mkdir(parents=True)
    (tmp_path / "python/nodes").mkdir()
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text(
        '[targets.dev]\nartifact_store = "file://outputs"\n'
    )
    (tmp_path / "python/providers/catalog.py").write_text("""
from dagnet.providers import Provider

class Catalog(Provider):
    mapping: dict[str, dict[str, int]]
""")
    (tmp_path / "python/nodes/orders.py").write_text("""
from dagnet.assets import asset

@asset(cache=True)
def orders(ctx, catalog):
    return list(catalog.mapping['columns'])

@asset(cache=False, depends_on=orders)
def summary(ctx):
    print('columns:', *ctx.result_of(orders).payload)
    return 1
""")
    command: list[str] = [str(Path(sys.executable).with_name("dgn")), "build", "--target", "dev", "--json"]
    columns: dict[str, int] = {"a": 1, "b": test_case.expected_size}
    reordered: dict[str, int] = dict(reversed(columns.items()))
    for settings, flags, cached, expected in (
        (columns, [], False, "columns: a b"),
        (reordered, ["--reuse"], False, "columns: b a"),
        (reordered, ["--reuse"], True, "columns: b a"),
        (reordered, [], False, "columns: b a"),
    ):
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [*command, *flags], cwd=tmp_path, capture_output=True, text=True, check=True,
            env={**os.environ, "MAPPING": json.dumps({"columns": settings})},
        )
        assert expected in result.stderr, result.stderr
        assert json.loads(result.stdout)["assets"]["orders"]["cached"] is cached
