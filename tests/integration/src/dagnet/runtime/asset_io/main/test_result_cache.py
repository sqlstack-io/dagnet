"""Return the original artifact version to downstream run processes on a hit."""

import json
import os
import sqlite3
import subprocess
import sys
from dataclasses import replace
from datetime import UTC, datetime, timedelta
from pathlib import Path
from uuid import UUID

import obstore
import pytest

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.assets import asset
from dagnet.engine.classes.asset_context import AssetContext
from dagnet.engine.main._run_asset import run_asset
from dagnet.runtime.asset_io.main.load_input import load_input
from tests.integration.src.dagnet.runtime.asset_io.main._test_types import (
    PayloadCase,
    ReachedEditCase,
)


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 2)], ids=lambda case: case.description
)
def test_given_a_cached_parent_when_building_then_readers_receive_the_original_output(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    project: Path = tmp_path / "dagnet_project.toml"
    project.write_text('[targets.dev]\nartifact_store = "file://outputs"\n')
    (tmp_path / "python/nodes").mkdir(parents=True)
    (tmp_path / "python/nodes/orders.py").write_text("""
from contextlib import contextmanager
from dagnet.assets import asset

@contextmanager
def session():
    yield

def quantity(values):
    return values["quantity"]

@asset(cache=True)
@session()
def orders(ctx):
    print("executing orders")
    assert not hasattr(ctx, "params")
    return quantity(ctx.vars)

@asset(depends_on=orders, cache=False)
def summary(ctx):
    value = ctx.result_of(orders).payload
    print("read", value)
    return value + 1
""")
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "build",
        "--project-dir",
        str(project.parent),
        "--target",
        "dev",
        "--json",
        "--vars",
        '{"quantity": 7}',
    ]
    for removed in (["--params", "{}"], ["--no-cache"]):
        rejected: subprocess.CompletedProcess[bytes] = subprocess.run(
            [*command, *removed], capture_output=True, check=False
        )
        assert rejected.returncode == 2 and removed[0].encode() in rejected.stderr
        assert b"executing orders" not in rejected.stderr
    first: dict = json.loads(subprocess.check_output(command))["assets"]
    command.insert(2, "--reuse")
    warm: subprocess.CompletedProcess = subprocess.run(
        command, capture_output=True, check=True
    )
    second: dict = json.loads(warm.stdout)["assets"]
    assert b"executing orders" not in warm.stderr and b"read 7" in warm.stderr
    assert second["orders"] == {"uri": first["orders"]["uri"], "cached": True}
    assert second["summary"]["uri"] != first["summary"]["uri"]
    bypass: dict = json.loads(subprocess.check_output(command[:2] + command[3:]))[
        "assets"
    ]
    assert (
        not bypass["orders"]["cached"]
        and bypass["orders"]["uri"] != first["orders"]["uri"]
    )
    assert (
        len(list((tmp_path / "outputs/snapshot=default/artifacts/orders").glob("v=*")))
        == test_case.expected_size
    )
    unread: subprocess.CompletedProcess[bytes] = subprocess.run(
        [*command[:-1], '{"quantity": 7, "region": "eu"}'],
        capture_output=True,
        check=True,
    )
    assert b"executing orders" in unread.stderr and b"read 7" in unread.stderr
    assert not json.loads(unread.stdout)["assets"]["orders"]["cached"]
    source: Path = tmp_path / "python/nodes/orders.py"
    source.write_text(
        source.read_text().replace(
            'return values["quantity"]', 'return values["quantity"] * 2'
        )
    )
    changed: subprocess.CompletedProcess = subprocess.run(
        command, capture_output=True, check=True
    )
    assert (
        b"read 14" in changed.stderr
        and not json.loads(changed.stdout)["assets"]["orders"]["cached"]
    )
    lock: Path = tmp_path / "uv.lock"
    for revision in (1, 2):
        lock.write_text(f"version = 1\nrevision = {revision}\n")
        fresh: dict = json.loads(subprocess.check_output(command))["assets"]["orders"]
        assert not fresh["cached"]
        assert json.loads(subprocess.check_output(command))["assets"]["orders"] == {
            "uri": fresh["uri"],
            "cached": True,
        }
    lock.unlink()
    for flags in ([], ["--reuse"]):
        missing: subprocess.CompletedProcess[bytes] = subprocess.run(
            [*command[:2], *flags, *command[3:]], capture_output=True
        )
        assert missing.returncode == 1 and not missing.stdout
        assert b"uv.lock" in missing.stderr and b"executing orders" not in missing.stderr


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 6)], ids=lambda case: case.description
)
def test_given_equal_input_content_when_reusing_then_only_changed_nodes_execute(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    calls: list[int] = []

    @asset()
    def orders(ctx: AssetContext) -> int:
        return int(str(ctx.vars["value"]))

    @asset(depends_on=orders, cache=True)
    def total(ctx: AssetContext) -> int:
        value: int = ctx.result_of(orders).payload
        calls.append(value)
        return value * int(str(ctx.vars["quantity"]))

    @asset(name="total", depends_on=orders, cache=True)
    def revised(ctx: AssetContext) -> int:
        value: int = ctx.result_of(orders).payload
        return value + int(str(ctx.vars["quantity"]))

    store: BlobStore = BlobStore(
        uri=uri, database=tmp_path / "control.db", cache=tmp_path / "a"
    )
    first: ArtifactVersion = ArtifactVersion(
        asset="orders", run_id=UUID("01932793-24bf-7ce5-98a7-f19e90c63817")
    )
    outputs: list[ArtifactVersion] = []
    for index, (value, function, quantity, config, bypass) in enumerate(
        (
            (2, total, 3, "default", False),
            (2, total, 3, "default", False),
            (2, total, 4, "default", False),
            (2, total, 3, "other", False),
            (4, total, 3, "default", False),
            (2, total, 3, "default", True),
            (2, revised, 3, "default", False),
        )
    ):
        source: ArtifactVersion = replace(
            first, run_id=UUID(int=first.run_id.int + index)
        )
        assert run_asset(
            store=store, function=orders, run_id=source.run_id, inputs={},
            vars={"value": value}, config_fingerprint=config,
        ) == source
        outputs.append(
            run_asset(
                store=store,
                function=function,
                run_id=source.run_id,
                inputs={"orders": source},
                vars={"quantity": quantity},
                config_fingerprint=config,
                reuse=not bypass,
            )
        )
    assert outputs[1] == outputs[0] and len(set(outputs)) == test_case.expected_size
    assert calls == [2, 2, 2, 4, 2]
    reader: BlobStore = BlobStore(
        uri=uri, database=tmp_path / "control.db", cache=tmp_path / "b"
    )
    assert [load_input(store=reader, version=v) for v in outputs] == [
        6,
        6,
        8,
        6,
        12,
        6,
        5,
    ]
    # A worker without the producer's index must see the same history, even
    # when newer versions have been published since the selected input.
    @asset(depends_on=orders)
    def recent(ctx: AssetContext) -> list[int]:
        return [item.payload for item in ctx.results_of(orders, limit=2)]

    fresh: BlobStore = BlobStore(uri=uri, database=tmp_path / "fresh.db", cache=tmp_path / "c")
    history: ArtifactVersion = run_asset(
        store=fresh, function=recent, run_id=source.run_id,
        inputs={"orders": replace(first, run_id=UUID(int=first.run_id.int + 4))},
    )
    assert load_input(store=fresh, version=history) == [4, 2]
    with reader.index.transaction() as db:
        assert [
            row[0]
            for row in db.execute("SELECT source_version FROM dgn_node_results WHERE status='reused'")
        ] == [version_prefix(outputs[0])]


@pytest.mark.parametrize(
    "test_case",
    [PayloadCase("expired then missing", 3)],
    ids=lambda case: case.description,
)
def test_given_an_unusable_cached_result_when_requested_then_execute_again(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    calls: list[int] = []

    @asset(cache=True, retention="1d")
    def orders(ctx: AssetContext) -> int:
        calls.append(1)
        return len(calls)

    store: BlobStore = BlobStore(
        uri=uri, database=tmp_path / "control.db", cache=tmp_path / "a"
    )
    run_id: UUID = UUID("01932793-24bf-7ce5-98a7-f19e90c63817")
    first: ArtifactVersion = run_asset(
        store=store, function=orders, run_id=run_id, inputs={}
    )
    prefix: str = version_prefix(first)
    manifest: Manifest = store.manifest(prefix).model_copy(
        update={"expires_at": datetime.now(UTC) - timedelta(seconds=1)}
    )
    obstore.put(
        store.backend,
        f"{prefix}/_manifest.json",
        manifest.model_dump_json().encode(),
    )
    second: ArtifactVersion = run_asset(
        store=store,
        function=orders,
        run_id=UUID(int=run_id.int + 1),
        inputs={},
        reuse=True,
    )
    assert second != first
    assert load_input(store=store, version=second) == 2
    obstore.delete(store.backend, f"{version_prefix(second)}/value.json")
    third: ArtifactVersion = run_asset(
        store=store,
        function=orders,
        run_id=UUID(int=run_id.int + 2),
        inputs={},
        reuse=True,
    )
    assert load_input(store=store, version=third) == test_case.expected_size


@pytest.mark.parametrize(
    "test_case",
    [PayloadCase("a branch reuses default, default never reuses a branch", 2)],
    ids=lambda case: case.description,
)
def test_given_a_named_snapshot_when_building_then_it_writes_apart_and_default_never_reuses_it(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    calls: list[str] = []

    @asset(cache=True)
    def orders(ctx: AssetContext) -> int:
        calls.append("built")
        return len(calls)

    store: BlobStore = BlobStore(
        uri=uri, database=tmp_path / "control.db", cache=tmp_path / "a"
    )
    run_id: UUID = UUID("01932793-24bf-7ce5-98a7-f19e90c63817")

    def build(offset: int, snapshot: str) -> ArtifactVersion:
        return run_asset(
            store=store,
            function=orders,
            run_id=UUID(int=run_id.int + offset),
            inputs={},
            reuse=True,
            snapshot=snapshot,
        )

    branch: ArtifactVersion = build(0, "my_branch")
    default: ArtifactVersion = build(1, "default")
    reused: ArtifactVersion = build(2, "my_branch")
    other: ArtifactVersion = build(3, "other_branch")
    assert version_prefix(branch).startswith("snapshot=my_branch/artifacts/orders/")
    assert version_prefix(default).startswith("snapshot=default/artifacts/orders/")
    assert (reused, other) == (branch, default)
    assert len(calls) == test_case.expected_size
    with pytest.raises(ArtifactError, match="reserved partition key: snapshot"):
        version_prefix(replace(default, partition=(("snapshot", "x"),)))


@pytest.mark.parametrize(
    "test_case",
    [
        ReachedEditCase(
            "a helper in a module the asset imports",
            edited="python/helpers/pricing.py",
            old="quantity * RATE",
            new="quantity * RATE + 1",
            expected_line=b"priced 7",
        ),
        ReachedEditCase(
            "a module the helper's module imports",
            edited="python/helpers/rates.py",
            old="RATE = 2",
            new="RATE = 30",
            expected_line=b"priced 90",
        ),
        ReachedEditCase("injected code", "python/providers/catalog.py", "return 0", "return 20", b"priced 6 20 3 date"),
        ReachedEditCase("provider import", "python/quantity.py", "OFFSET = 0", "OFFSET = 10", b"priced 6 10 3 date"),
        ReachedEditCase("resolved settings", "catalog.env", "SIZE=3", "SIZE=7", b"priced 6 0 7 date"),
        ReachedEditCase("typed configuration", "catalog.env", "2026-01-01", "2026-01-02", b"priced 6 0 3 date 2026-01-02"),
    ],
    ids=lambda case: case.description,
)
def test_given_a_cached_asset_when_a_module_it_reaches_changes_then_it_runs_again(
    tmp_path: Path, test_case: ReachedEditCase
) -> None:
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text('[targets.dev]\nartifact_store = "file://outputs"\nenv_file = "catalog.env"\n')
    files: dict[str, str] = {
        "catalog.env": "CATALOG_BATCH_SIZE=3\nDAY=2026-01-01\n",
        "python/quantity.py": "OFFSET = 0\n",
        "python/providers/catalog.py": """
from datetime import date
from dagnet.providers import Provider
from python.quantity import OFFSET

class Catalog(Provider):
    catalog_batch_size: int
    day: date
    def model_post_init(self, context):
        print('configured catalog')
    def setup(self, ctx):
        print('setup catalog')
        self._day = type(self.day).__name__
    def rate(self):
        return 0 + OFFSET

class Unused(Provider):
    required_setting: int
""",
        "python/nodes/orders.py": (
            "from dagnet.assets import asset\nfrom python.helpers.pricing import price\n\n\n"
            "@asset(cache=True)\ndef orders(ctx, catalog):\n"
            "    values = [price(3), catalog.rate(), catalog.catalog_batch_size, catalog._day, catalog.day.isoformat()]\n"
            "    print('priced', *values)\n    return values\n"
        ),
        "python/helpers/pricing.py": (
            "from python.helpers.rates import RATE\n\n\ndef price(quantity):\n    return quantity * RATE\n"
        ),
        "python/helpers/rates.py": "RATE = 2\n",
    }
    for name, text in files.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text)
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "build",
        "--project-dir",
        str(tmp_path),
        "--target",
        "dev",
        "--json",
        "--reuse",
    ]
    environment: dict[str, str] = {**os.environ, "PYTHONDONTWRITEBYTECODE": "1"}
    subprocess.run(command, capture_output=True, check=True, env=environment)
    warm: subprocess.CompletedProcess[bytes] = subprocess.run(
        command, capture_output=True, check=True, env=environment
    )
    (tmp_path / test_case.edited).write_text(files[test_case.edited].replace(test_case.old, test_case.new))
    edited: subprocess.CompletedProcess[bytes] = subprocess.run(
        command, capture_output=True, check=True, env=environment
    )

    assert b"setup catalog" not in warm.stderr
    assert edited.stderr.count(b"configured catalog") == 1, edited.stderr
    assert (
        json.loads(warm.stdout)["assets"]["orders"]["cached"],
        json.loads(edited.stdout)["assets"]["orders"]["cached"],
        test_case.expected_line in edited.stderr,
    ) == (True, False, True), test_case.description


@pytest.mark.parametrize(
    "test_case", [PayloadCase("same payload, changed definition", 7)], ids=lambda case: case.description
)
def test_given_equal_outputs_when_the_decorator_changes_then_descendants_rebuild(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    nodes: Path = tmp_path / "python/nodes"
    nodes.mkdir(parents=True)
    (tmp_path / "pyproject.toml").touch()
    (tmp_path / "uv.lock").write_text("version = 1\n")
    (tmp_path / "dagnet_project.toml").write_text(
        'default_target="dev"\n[targets.dev]\nartifact_store="file://outputs"\n'
    )
    (nodes / "orders.py").write_text(f"""
import os
from dataclasses import asdict
from dagnet.assets import asset

@asset(tags=[os.environ['ORDERS_TAG']])
def orders(ctx):
    return {test_case.expected_size}

@asset(depends_on=orders, cache=True)
def total(ctx):
    return ctx.result_of(orders).payload

@asset(depends_on=total, cache=True)
def summary(ctx):
    return ctx.result_of(total).payload

@asset(depends_on=orders, cache=True)
def receipt(ctx):
    return asdict(ctx.result_of(orders))['run_id']

@asset(depends_on=orders, cache=True)
def recent(ctx):
    return len(ctx.results_of(orders, limit=2))
""")
    command: list[str] = [str(Path(sys.executable).with_name("dgn")), "build", "--json"]
    for tag, flags, hits in (
        ("daily", [], set()),
        ("daily", ["--reuse"], {"total", "summary"}),
        ("weekly", ["--reuse", "--select", "total+"], set()),
        ("weekly", ["--reuse"], set()),
        ("weekly", ["--reuse"], {"total", "summary"}),
    ):
        output: bytes = subprocess.check_output(
            [*command, *flags], cwd=tmp_path, env={**os.environ, "ORDERS_TAG": tag}
        )
        assets: dict = json.loads(output)["assets"]
        assert hits.issubset(assets)
        assert all(item["cached"] == (name in hits) for name, item in assets.items())
    with sqlite3.connect(tmp_path / ".dagnet/control.db") as db:
        hashes: list[tuple[str]] = db.execute(
            """SELECT version_hash FROM dgn_node_results JOIN dgn_fingerprints USING(execution_id)
               WHERE node_name='total' ORDER BY requested_version"""
        ).fetchall()
        assert len(hashes) == 3 and hashes[0] == hashes[1] != hashes[2]
        assert dict(db.execute(
            """SELECT node_name,read_mode FROM dgn_node_results JOIN dgn_consumption USING(execution_id)
               WHERE input_name='orders'"""
        )) == {"total": "payload", "receipt": "version", "recent": "history"}
        assert all(
            run and version.endswith(f"/v={run}")
            for version, run in db.execute(
                "SELECT input_version,source_run_id FROM dgn_consumption WHERE input_count>0"
            )
        )
        db.execute("UPDATE dgn_consumption SET evidence_json='{' WHERE read_mode='payload'")
    repaired: bytes = subprocess.check_output(
        [*command, "--reuse", "--select", "total"], cwd=tmp_path, env={**os.environ, "ORDERS_TAG": "weekly"}
    )
    assert not json.loads(repaired)["assets"]["total"]["cached"]
