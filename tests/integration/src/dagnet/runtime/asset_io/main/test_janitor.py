"""Exercise opt-in cleanup using the packaged command and real manifests."""

import hashlib
import json
import subprocess
import sys
from dataclasses import replace
from datetime import UTC, datetime, timedelta
from pathlib import Path
from unittest.mock import DEFAULT, Mock
from uuid import UUID, uuid4

import obstore
import pytest
from obstore.exceptions import AlreadyExistsError

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import (
    ArchiveMarker,
    ArtifactVersion,
    Manifest,
    Reservation,
)
from dagnet.janitor._helpers.retire_versions import retire_versions
from dagnet.janitor.main.run_janitor import run_janitor
from dagnet.janitor.models import Policy
from dagnet.runtime.asset_io.main.load_input import load_input
from dagnet.runtime.asset_io.main.save_output import save_output
from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


@pytest.mark.parametrize(
    "test_case", [PayloadCase("keep", 3), PayloadCase("transient", 3)], ids=lambda case: case.description
)
def test_given_mismatched_receipts_when_retiring_then_only_owned_versions_are_removed(
    tmp_path: Path, test_case: PayloadCase
) -> None:
    uri: str = (tmp_path / "objects").as_uri()
    store: BlobStore = BlobStore(
        uri=uri, cache=tmp_path, database=tmp_path / "index.db"
    )
    version: ArtifactVersion = ArtifactVersion(
        asset="orders",
        run_id=UUID("01932793-24bf-7ce5-98a7-f19e90c63817"),
        snapshot="review",
        retention=test_case.description,
    )
    borrowed: ArtifactVersion = replace(version, snapshot="default")
    save_output(store=store, version=version, value=7)
    save_output(store=store, version=borrowed, value=7)
    prefix: str = version_prefix(version)
    record: dict = {
        "node_name": "orders",
        "requested_version": prefix,
        "store_hash": hashlib.sha256(uri.encode()).hexdigest(),
        "digest": store.manifest(prefix).digest,
    }
    rejected: list[dict] = [
        {**record, "store_hash": "0" * 64},
        {**record, "digest": "1" * 64},
        {**record, "requested_version": version_prefix(borrowed)},
    ]
    assert retire_versions((uri, "review", json.dumps(rejected))) == test_case.expected_size
    assert load_input(store=store, version=version) == 7
    assert retire_versions((uri, "review", json.dumps([record]))) == 0
    assert store.reservation(prefix) is None
    assert load_input(store=store, version=borrowed) == 7


@pytest.mark.parametrize(
    "test_case", [PayloadCase("unknown owner", 5)], ids=lambda case: case.description
)
def test_given_a_missing_index_when_scanning_then_report_and_preserve_the_upload(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    project: Path = tmp_path / "dagnet_project.toml"
    project.write_text(
        f'[targets.dev]\nartifact_store = "{uri}"\n[janitor]\nenabled = true\n'
    )
    store: BlobStore = open_artifact_store(project=project, target="dev")
    version: ArtifactVersion = ArtifactVersion(
        asset="orders", run_id=UUID("01932793-24bf-7ce5-98a7-f19e90c63817")
    )
    prefix: str = version_prefix(version)
    claim: Reservation = Reservation(
        owner=uuid4(), version=version, files=("data/part", "missing")
    )
    obstore.put(
        store.backend, f"{prefix}/_VERSION.json", claim.model_dump_json().encode()
    )
    obstore.put(store.backend, f"{prefix}/data/part", b"items")
    obstore.put(store.backend, f"{prefix}/unrelated", b"ignored")
    result: subprocess.CompletedProcess = subprocess.run(
        [
            str(Path(sys.executable).with_name("dgn")),
            "janitor",
            "--project-dir",
            str(project.parent),
            "--target",
            "dev",
            "--scan-store",
            "--auto-approve",
            "--json",
        ],
        capture_output=True,
        check=True,
    )
    report: dict = json.loads(result.stdout)
    assert report["applied"] == 0 and not report["candidates"]
    (upload,) = report["incomplete_uploads"]
    assert upload["run_id"] == str(version.run_id) and upload["prefix"] == prefix
    assert (
        upload["size_bytes"] == test_case.expected_size and upload["age_seconds"] >= 0
    )
    assert b"new run ID" in result.stderr
    with pytest.raises(AlreadyExistsError, match="new run ID"):
        save_output(store=store, version=version, value=True)
    assert store.reservation(prefix) == claim
    assert bytes(obstore.get(store.backend, f"{prefix}/data/part").bytes()) == b"items"
    retry: ArtifactVersion = replace(version, run_id=UUID(int=version.run_id.int + 1))
    save_output(store=store, version=retry, value=True)
    assert load_input(store=store, version=retry) is True


@pytest.mark.parametrize(
    "test_case",
    [PayloadCase("interrupted cleanup", 1)],
    ids=lambda case: case.description,
)
def test_given_an_interrupted_delete_when_resuming_then_only_metadata_remains_to_clean(
    tmp_path: Path, uri: str, test_case: PayloadCase, monkeypatch: pytest.MonkeyPatch
) -> None:
    store: BlobStore = BlobStore(
        database=tmp_path / "control.db", uri=uri, cache=tmp_path / "cache"
    )
    version: ArtifactVersion = ArtifactVersion(
        asset="orders",
        run_id=UUID("01932793-24bf-7ce5-98a7-f19e90c63817"),
        retention="transient",
    )
    save_output(store=store, version=version, value=1)
    prefix: str = version_prefix(version)
    manifest: Manifest = store.manifest(prefix).model_copy(
        update={"expires_at": datetime.now(UTC) - timedelta(days=1)}
    )
    obstore.put(
        store.backend, f"{prefix}/_manifest.json", manifest.model_dump_json().encode()
    )
    assert store.rebuild_index() == 1
    with monkeypatch.context() as patch:
        delete: Mock = Mock(
            wraps=obstore.delete,
            side_effect=[DEFAULT, DEFAULT, InterruptedError(), DEFAULT],
        )
        patch.setattr(obstore, "delete", delete)
        with pytest.raises(InterruptedError):
            run_janitor(store=store, policy=Policy(enabled=True), approve=bool)
        assert delete.call_args_list[2].args[1] == f"{prefix}/_VERSION.json"
    assert store.rebuild_index() == 0
    preview, applied = run_janitor(
        store=store, policy=Policy(enabled=True), approve=bool
    )
    assert applied == test_case.expected_size and preview[0].action == "finish_delete"
    assert store.reservation(prefix) is None
    assert run_janitor(store=store, policy=Policy(enabled=True), approve=bool) == (
        (),
        0,
    )


@pytest.mark.parametrize(
    "test_case", [PayloadCase("lost task", 1)], ids=lambda case: case.description
)
def test_given_incomplete_uploads_when_one_task_is_lost_then_only_its_files_are_removed(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    store: BlobStore = BlobStore(
        database=tmp_path / "control.db", uri=uri, cache=tmp_path / "cache"
    )
    active: ArtifactVersion = ArtifactVersion(
        asset="orders",
        run_id=UUID("01932793-24bf-7ce5-98a7-f19e90c63817"),
        item="active",
    )
    lost: ArtifactVersion = replace(active, item="lost")
    owners: dict[ArtifactVersion, UUID] = {active: uuid4(), lost: uuid4()}
    for version in (active, lost):
        prefix: str = version_prefix(version)
        store.index.begin(prefix=prefix, owner=owners[version])
        claim: Reservation = Reservation(
            owner=owners[version], version=version, files=("part", "missing")
        )
        obstore.put(
            store.backend, f"{prefix}/_VERSION.json", claim.model_dump_json().encode()
        )
        obstore.put(store.backend, f"{prefix}/part", b"1")
    with store.index.upload_lock(owners[active]):
        preview, applied = run_janitor(
            store=store, policy=Policy(enabled=True), approve=bool
        )
    assert applied == 1 and preview[0].prefix == version_prefix(lost)
    with pytest.raises(FileNotFoundError):
        obstore.head(store.backend, f"{version_prefix(lost)}/part")
    save_output(store=store, version=lost, value=True)
    assert load_input(store=store, version=lost) is True
    assert (
        obstore.head(store.backend, f"{version_prefix(active)}/part")["size"]
        == test_case.expected_size
    )


@pytest.mark.parametrize(
    "test_case", [PayloadCase("orders", 3)], ids=lambda case: case.description
)
def test_given_expired_versions_when_cleaning_then_archive_precedes_deletion(
    tmp_path: Path, uri: str, test_case: PayloadCase
) -> None:
    project: Path = tmp_path / "dagnet_project.toml"
    config: str = f'[targets.dev]\nartifact_store = "{uri}"\n'
    project.write_text(config)
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "janitor",
        "--project-dir",
        str(project.parent),
        "--json",
    ]
    disabled: subprocess.CompletedProcess = subprocess.run(
        [*command, "--target", "dev", "--auto-approve"], capture_output=True
    )
    assert disabled.returncode == 1 and b"enabled = true" in disabled.stderr
    assert not (tmp_path / ".dagnet").exists()
    project.write_text(config + "[janitor]\nenabled = true\n")
    jobs: Path = tmp_path / "orchestration/jobs"
    jobs.mkdir(parents=True)
    (jobs / "daily_job.toml").write_text(
        'name = "daily_job"\ndescription = "Daily cleanup"\ntargets = ["dev"]\n[janitor]\nretention_days = 2\narchive_retention_days = 7\nexclude_patterns = ["transient/excluded/*"]\n'
    )
    command.extend(["--job", "daily_job"])
    store: BlobStore = open_artifact_store(project=project, target="dev")
    old: ArtifactVersion = ArtifactVersion(
        asset="orders",
        run_id=UUID("01932793-24bf-7ce5-98a7-f19e90c63817"),
        retention="1d",
    )
    latest: ArtifactVersion = replace(old, run_id=UUID(int=old.run_id.int + 1))
    transient: ArtifactVersion = replace(old, retention="transient")
    excluded: ArtifactVersion = replace(transient, asset="excluded")
    pinned: ArtifactVersion = replace(transient, asset="pinned")
    now: datetime = datetime.now(UTC)
    for version in (old, latest, transient, excluded, pinned):
        save_output(store=store, version=version, value=[1])
        prefix: str = version_prefix(version)
        manifest: Manifest = store.manifest(prefix).model_copy(
            update={
                "committed_at": now - timedelta(days=4),
                "expires_at": now - timedelta(days=3),
            }
        )
        obstore.put(
            store.backend,
            f"{prefix}/_manifest.json",
            manifest.model_dump_json().encode(),
        )
    store.pin(pinned)
    store.index.database.unlink()
    store = open_artifact_store(project=project, target="dev")
    assert store.rebuild_index() == 5
    untracked: str = f"{version_prefix(transient)}/other.txt"
    obstore.put(store.backend, untracked, b"untouched")
    preview: dict = json.loads(subprocess.check_output(command))
    assert preview["applied"] == 0
    assert {row["action"] for row in preview["candidates"]} == {
        "archive",
        "delete_transient",
    }
    assert load_input(store=store, version=old) == [1]
    command.append("--auto-approve")
    assert json.loads(subprocess.check_output(command))["applied"] == 2
    with pytest.raises(ArtifactError, match="Archived"):
        load_input(store=store, version=old)
    with pytest.raises(FileNotFoundError):
        load_input(store=store, version=transient)
    assert bytes(obstore.get(store.backend, untracked).bytes()) == b"untouched"
    path: str = version_prefix(old)
    assert (
        obstore.head(store.backend, f"{path}/value.json")["size"]
        == test_case.expected_size
    )
    assert json.loads(subprocess.check_output(command))["applied"] == 0
    marker: ArchiveMarker = ArchiveMarker(
        asset=old.asset,
        run_id=old.run_id,
        archived_at=now - timedelta(days=2),
        delete_after=now - timedelta(days=1),
    )
    obstore.put(
        store.backend, f"{path}/_ARCHIVED.json", marker.model_dump_json().encode()
    )
    assert (
        json.loads(subprocess.check_output([*command, "--scan-store"]))["applied"] == 1
    )
    with pytest.raises(FileNotFoundError):
        obstore.head(store.backend, f"{path}/value.json")
    for preserved in (latest, pinned, excluded):
        assert load_input(store=store, version=preserved) == [1]
    with store.index.transaction() as db:
        assert (
            db.execute(
                "SELECT COUNT(*) FROM dgn_janitor_audit WHERE job='daily_job'"
            ).fetchone()[0]
            == 3
        )
