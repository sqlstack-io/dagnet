"""Exchange results between run processes with separate cache directories."""

import operator
import sqlite3
from dataclasses import replace
from pathlib import Path
from uuid import UUID

import pandas
import polars
import pyarrow
import pytest
from obstore.exceptions import AlreadyExistsError

from dagnet.artifacts import ArtifactDir, ArtifactFile
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.artifacts.models import ArtifactVersion
from dagnet.assets import asset
from dagnet.engine.classes.asset_context import AssetContext
from dagnet.engine.main._run_asset import run_asset
from dagnet.python_nodes.models import Discovered, Item
from dagnet.runtime.asset_io.main.load_input import load_input
from dagnet.runtime.asset_io.main.save_output import save_output
from tests.integration.src.dagnet.runtime.asset_io.main._test_types import (
    CodecCase,
    InvalidCase,
    PayloadCase,
)

_VERSION: ArtifactVersion = ArtifactVersion(
    asset="orders",
    run_id=UUID("01932793-24bf-7ce5-98a7-f19e90c63817"),
    partition=(("day", "2026-01-02"),),
    item="blue",
)


@pytest.mark.parametrize(
    "test_case", [PayloadCase("counts", 43)], ids=lambda case: case.description
)
def test_given_two_targets_when_reusing_version_keys_then_stores_are_isolated(
    tmp_path: Path, bucket: str, test_case: PayloadCase
) -> None:
    project: Path = tmp_path / "dagnet_project.toml"
    project.write_text(
        '[targets.local]\nartifact_store = "file://.dagnet/artifacts/"\n'
        f'[targets.shared]\nartifact_store = "{bucket}"\n'
    )
    first: BlobStore = open_artifact_store(project=project, target="local")
    second: BlobStore = open_artifact_store(project=project, target="shared")
    assert first.uri == (tmp_path / ".dagnet/artifacts").as_uri()
    save_output(store=first, version=_VERSION, value=0)
    save_output(store=second, version=_VERSION, value=test_case.expected_size)
    assert load_input(store=first, version=_VERSION) == 0
    assert load_input(store=second, version=_VERSION) == test_case.expected_size
    with pytest.raises(ArtifactError, match="targets.unknown"):
        open_artifact_store(project=project, target="unknown")


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 6)], ids=lambda case: case.description
)
def test_given_two_assets_when_run_processes_exchange_files_then_scratch_is_disposable(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    scratch: list[Path] = []

    @asset(retention="90d")
    def export(ctx: AssetContext) -> ArtifactDir:
        root: Path = ctx.scratch_dir("export")
        scratch.append(root)
        (root / "data").write_bytes(b"orders")
        return ArtifactDir.from_path(root)

    @asset(depends_on=export, retention="transient")
    def count(ctx: AssetContext) -> int:
        directory: ArtifactDir = ctx.result_of(export).payload
        scratch.append(directory.download())
        with directory.open("data") as stream:
            return len(stream.read())

    producer: BlobStore = BlobStore(
        database=tmp_path / "control.db", uri=uri, cache=tmp_path / "a"
    )
    consumer: BlobStore = BlobStore(
        database=tmp_path / "control.db", uri=uri, cache=tmp_path / "b"
    )
    source: ArtifactVersion = run_asset(
        store=producer, function=export, run_id=_VERSION.run_id, inputs={}
    )
    assert not scratch[0].exists()
    assert source.retention == "90d"
    result: ArtifactVersion = run_asset(
        store=consumer,
        function=count,
        run_id=_VERSION.run_id,
        inputs={"export": source},
    )
    assert result.retention == "transient"
    assert not scratch[1].exists()
    assert load_input(store=producer, version=result) == test_case.expected_size
    with producer.index.transaction() as db:
        rows: list[sqlite3.Row] = db.execute(
            "SELECT * FROM dgn_artifacts ORDER BY prefix"
        ).fetchall()
        assert [row["status"] for row in rows] == ["committed", "committed"]
        assert [row["size"] for row in rows] == [test_case.expected_size, 1]
        assert all(row["expires_at"] and len(row["digest"]) == 64 for row in rows)
    recovered: BlobStore = BlobStore(
        database=tmp_path / "recovered.db", uri=uri, cache=tmp_path / "c"
    )
    assert recovered.rebuild_index() == 2
    with recovered.index.transaction() as db:
        assert (
            db.execute("SELECT * FROM dgn_artifacts ORDER BY prefix").fetchall() == rows
        )
    assert not recovered.cache.exists()


@pytest.mark.parametrize(
    "test_case",
    [
        CodecCase("JSON", dict, operator.eq),
        CodecCase("Polars", polars.DataFrame, polars.DataFrame.equals),
        CodecCase("Pandas", pandas.DataFrame, pandas.DataFrame.equals),
        CodecCase("Arrow", pyarrow.table, pyarrow.Table.equals),
    ],
    ids=lambda case: case.description,
)
def test_given_structured_data_when_published_then_run_processes_share_one_immutable_version(
    tmp_path: Path, uri: str, test_case: CodecCase
) -> None:
    producer: BlobStore = BlobStore(
        database=tmp_path / "control.db", uri=uri, cache=tmp_path / "a"
    )
    consumer: BlobStore = BlobStore(
        database=tmp_path / "control.db", uri=uri, cache=tmp_path / "b"
    )
    value: object = test_case.make({"count": [12, None, 9]})
    path: str = save_output(store=producer, version=_VERSION, value=value)
    assert (
        path == f"{uri}/snapshot=default/artifacts/orders/day=2026-01-02/v={_VERSION.run_id}/item=blue"
    )
    with pytest.raises(AlreadyExistsError):
        save_output(store=producer, version=_VERSION, value=0)
    result: object = load_input(store=consumer, version=_VERSION)
    assert type(result) is type(value)
    assert test_case.expected_equal(value, result)


@pytest.mark.parametrize(
    "test_case", [PayloadCase("reclaimed item", 37)], ids=lambda case: case.description
)
def test_given_a_reclaimed_item_when_the_old_worker_writes_late_then_the_winner_is_unchanged(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    store: BlobStore = BlobStore(database=tmp_path / "control.db", uri=uri, cache=tmp_path / "a")
    winner: ArtifactVersion = replace(_VERSION, claim=UUID("01932793-24bf-7ce5-98a7-f19e90c63819"))
    stale: ArtifactVersion = replace(_VERSION, claim=UUID("01932793-24bf-7ce5-98a7-f19e90c63818"))
    path: str = save_output(store=store, version=winner, value=test_case.expected_size)
    assert path.endswith(f"/item=blue/claim={winner.claim}")
    save_output(store=store, version=stale, value=-1)
    reader: BlobStore = BlobStore(database=tmp_path / "reader.db", uri=uri, cache=tmp_path / "b")
    assert load_input(store=reader, version=winner) == test_case.expected_size


@pytest.mark.parametrize(
    "test_case", [PayloadCase("second item", 37)], ids=lambda case: case.description
)
def test_given_a_runtime_producer_when_reading_a_bound_item_then_its_arguments_reach_the_asset(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    @asset()
    def orders(ctx: AssetContext) -> Discovered:
        return Discovered(items=(Item("z", args={"count": 5}), Item("a", args={"count": 36})), max_parallel=2)

    @asset(for_each=orders)
    def summary(ctx: AssetContext, count: int) -> int:
        return count + 1

    store: BlobStore = BlobStore(database=tmp_path / "control.db", uri=uri, cache=tmp_path / "a")
    source: object = run_asset(store=store, function=orders, run_id=_VERSION.run_id, inputs={})
    assert isinstance(source, ArtifactVersion)
    batch: object = load_input(store=store, version=source)
    assert isinstance(batch, Discovered) and batch.max_parallel == 2
    assert [item.id for item in batch.items] == ["z", "a"]
    output: object = run_asset(store=store, function=summary, run_id=_VERSION.run_id, inputs={"orders": source}, item="a")
    assert isinstance(output, ArtifactVersion)
    assert load_input(store=store, version=output) == test_case.expected_size
    with pytest.raises(ArtifactError, match="Duplicate runtime item"):
        save_output(store=store, version=_VERSION, value=Discovered(items=(Item("z"), Item("z"))))


@pytest.mark.parametrize(
    "test_case",
    [PayloadCase("multipart", 17_000_000), PayloadCase("empty", 0)],
    ids=lambda case: case.description,
)
def test_given_a_directory_when_opening_one_file_then_the_other_files_stay_remote(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    source: Path = tmp_path / "input"
    source.mkdir()
    weights: Path = source / "weights.bin"
    weights.write_bytes(b"x" * test_case.expected_size)
    (source / "settings.json").write_bytes(b"{}")
    producer: BlobStore = BlobStore(
        database=tmp_path / "control.db", uri=uri, cache=tmp_path / "a"
    )
    consumer: BlobStore = BlobStore(
        database=tmp_path / "control.db", uri=uri, cache=tmp_path / "b"
    )
    save_output(store=producer, version=_VERSION, value=ArtifactDir.from_path(source))
    handle: object = load_input(store=consumer, version=_VERSION)
    assert isinstance(handle, ArtifactDir)
    assert not consumer.cache.exists()
    with handle.open("settings.json") as stream:
        assert stream.read() == b"{}"
    assert [p.stat().st_size for p in consumer.cache.iterdir()] == [2]
    assert (handle.download() / weights.name).read_bytes() == weights.read_bytes()
    single: ArtifactVersion = replace(_VERSION, item="one", retention="transient")
    save_output(store=producer, version=single, value=ArtifactFile.from_path(weights))
    file: object = load_input(store=consumer, version=single)
    assert isinstance(file, ArtifactFile)
    assert file.download().read_bytes() == weights.read_bytes()


@pytest.mark.parametrize(
    "test_case",
    [
        InvalidCase(f"invalid {item}", item, "Invalid artifact path")
        for item in ("..", "nested/path", "_ARCHIVED.json", "", "a\\b")
    ],
    ids=lambda case: case.description,
)
def test_given_an_invalid_key_when_publishing_then_no_artifact_is_written(
    tmp_path: Path, local: str, test_case: InvalidCase
) -> None:
    store: BlobStore = BlobStore(
        database=tmp_path / "control.db", uri=local, cache=tmp_path / "cache"
    )
    with pytest.raises(ArtifactError, match=test_case.expected_error):
        save_output(
            store=store, version=replace(_VERSION, item=test_case.item), value=True
        )
    assert not list(tmp_path.rglob("_VERSION.json"))


@pytest.mark.parametrize(
    "test_case", [PayloadCase("cached JSON", 3)], ids=lambda case: case.description
)
def test_given_a_warm_cache_when_reading_then_digest_and_archive_status_still_apply(
    tmp_path: Path, local: str, test_case: PayloadCase
) -> None:
    store: BlobStore = BlobStore(
        database=tmp_path / "control.db", uri=local, cache=tmp_path / "cache"
    )
    save_output(store=store, version=_VERSION, value=[1])
    payload: Path = next(tmp_path.rglob("value.json"))
    assert payload.stat().st_size == test_case.expected_size
    assert load_input(store=store, version=_VERSION) == [1]
    payload.unlink()
    assert load_input(store=store, version=_VERSION) == [1]
    payload.write_bytes(b"[2]")
    next(store.cache.iterdir()).write_bytes(b"[3]")
    with pytest.raises(ArtifactError, match="Corrupt artifact"):
        load_input(store=store, version=_VERSION)
    (payload.parent / "_ARCHIVED.json").write_bytes(b"{}")
    with pytest.raises(ArtifactError, match="Archived"):
        load_input(store=store, version=_VERSION)
