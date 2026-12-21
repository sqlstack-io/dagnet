"""Exercise opt-in cleanup using the packaged command and real manifests."""

import json
import subprocess
import sys
from dataclasses import replace
from datetime import UTC, datetime, timedelta
from pathlib import Path
from uuid import UUID

import obstore
import pytest

from dagnet import open_artifact_store
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import (
    ArchiveMarker,
    ArtifactVersion,
    Manifest,
    Reservation,
)
from dagnet.janitor.main.run_janitor import run_janitor
from dagnet.janitor.models import Policy
from dagnet.runtime.asset_io.main.load_input import load_input
from dagnet.runtime.asset_io.main.save_output import save_output
from tests.integration.src.dagnet.runtime.asset_io.main._test_types import PayloadCase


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
    for version in (active, lost):
        prefix: str = version_prefix(version)
        store.index.begin(prefix)
        claim: Reservation = Reservation(version=version, files=("part", "missing"))
        obstore.put(
            store.backend, f"{prefix}/_VERSION.json", claim.model_dump_json().encode()
        )
        obstore.put(store.backend, f"{prefix}/part", b"1")
    store.index.task_ended(prefix=version_prefix(lost), status="LOST")
    preview, applied = run_janitor(
        store=store, policy=Policy(enabled=True), approve=bool
    )
    assert applied == 1 and preview[0].prefix == version_prefix(lost)
    with pytest.raises(FileNotFoundError):
        obstore.head(store.backend, f"{version_prefix(lost)}/part")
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
    project: Path = tmp_path / "dagnet.toml"
    config: str = f'[targets.dev]\nartifact_store = "{uri}"\n'
    project.write_text(config)
    command: list[str] = [
        str(Path(sys.executable).with_name("dgn")),
        "janitor",
        "--project",
        str(project),
        "--json",
    ]
    disabled: subprocess.CompletedProcess = subprocess.run(
        [*command, "--target", "dev", "--auto-approve"], capture_output=True
    )
    assert disabled.returncode == 1 and b"enabled = true" in disabled.stderr
    assert not (tmp_path / ".dagnet").exists()
    project.write_text(
        config
        + '[janitor]\nenabled = true\n[janitor.jobs.daily]\ntarget = "dev"\nexclude_patterns = ["transient/excluded/*"]\n'
    )
    command.extend(["--job", "daily"])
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
    assert store.rebuild_index() == 5
    with store.index.transaction() as db:
        db.execute(
            "UPDATE dgn_artifacts SET pinned=1 WHERE prefix=?",
            (version_prefix(pinned),),
        )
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
                "SELECT COUNT(*) FROM dgn_janitor_audit WHERE job='daily'"
            ).fetchone()[0]
            == 3
        )
