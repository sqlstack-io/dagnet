"""Return the original artifact version to downstream workers on a hit."""

from dataclasses import replace
from datetime import UTC, datetime, timedelta
from pathlib import Path
from uuid import UUID

import obstore
import pytest

from dagnet import asset, run_asset
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.classes.asset_context import AssetContext
from dagnet.runtime.asset_io.main.load_input import load_input
from dagnet.runtime.asset_io.main.save_output import save_output
from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 6)], ids=lambda case: case.description
)
def test_given_equal_input_content_when_reusing_then_only_changed_nodes_execute(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    calls: list[int] = []

    @asset(cache=True)
    def total(ctx: AssetContext, orders: int) -> int:
        calls.append(orders)
        return orders * int(str(ctx.params["quantity"]))

    @asset(name="total", cache=True)
    def revised(ctx: AssetContext, orders: int) -> int:
        return orders + int(str(ctx.params["quantity"]))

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
        save_output(store=store, version=source, value=value)
        outputs.append(
            run_asset(
                store=store,
                function=function,
                run_id=source.run_id,
                inputs={"orders": source},
                params={"quantity": quantity},
                config_fingerprint=config,
                no_cache=bypass,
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
    with reader.index.transaction() as db:
        assert [
            row[0]
            for row in db.execute("SELECT source FROM dgn_asset_results WHERE cached=1")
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
        store=store, function=orders, run_id=UUID(int=run_id.int + 1), inputs={}
    )
    assert second != first
    assert load_input(store=store, version=second) == 2
    obstore.delete(store.backend, f"{version_prefix(second)}/value.json")
    third: ArtifactVersion = run_asset(
        store=store, function=orders, run_id=UUID(int=run_id.int + 2), inputs={}
    )
    assert load_input(store=store, version=third) == test_case.expected_size
