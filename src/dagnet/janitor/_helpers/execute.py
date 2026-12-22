"""Operate on declared payload keys only, never a recursive prefix delete."""

from contextlib import suppress
from datetime import datetime, timedelta
from sqlite3 import Connection

import obstore

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.component import component
from dagnet.artifacts.models import ArchiveMarker, Manifest, Reservation
from dagnet.janitor.models import Candidate, Policy
from dagnet.janitor.types import Action


def execute(
    *,
    store: BlobStore,
    db: Connection,
    candidate: Candidate,
    policy: Policy,
    now: datetime,
    job: str | None,
) -> None:
    prefix: str = candidate.prefix
    if candidate.action == Action.ARCHIVE:
        manifest: Manifest = store.manifest(prefix)
        marker: ArchiveMarker = ArchiveMarker(
            asset=manifest.version.asset,
            run_id=manifest.version.run_id,
            archived_at=now,
            delete_after=now + timedelta(days=policy.archive_retention_days),
        )
        obstore.put(
            store.backend,
            f"{prefix}/_ARCHIVED.json",
            marker.model_dump_json().encode(),
            mode="create",
        )
        db.execute(
            "UPDATE dgn_artifacts SET status='archived', archived_at=? WHERE base=? AND prefix=?",
            (now.isoformat(), store.uri, prefix),
        )
    else:
        _delete(store=store, candidate=candidate)
        if candidate.action == Action.DELETE_ORPHAN:
            db.execute(
                "DELETE FROM dgn_artifacts WHERE base=? AND prefix=?",
                (store.uri, prefix),
            )
        else:
            db.execute(
                "UPDATE dgn_artifacts SET status='deleted' WHERE base=? AND prefix=?",
                (store.uri, prefix),
            )
    db.execute(
        "INSERT INTO dgn_janitor_audit(base,prefix,action,performed_at,job) VALUES (?,?,?,?,?)",
        (store.uri, prefix, candidate.action, now.isoformat(), job),
    )


def _delete(*, store: BlobStore, candidate: Candidate) -> None:
    prefix: str = candidate.prefix
    claim: Reservation | None = store.reservation(prefix)
    if claim is None:
        if candidate.action in {Action.DELETE_ORPHAN, Action.FINISH_DELETE}:
            return
        raise ArtifactError(f"Missing reservation: {prefix}")
    if candidate.action == Action.FINISH_DELETE:
        if claim.deleted_digest != candidate.digest:
            raise ArtifactError(f"Deletion evidence changed: {prefix}")
        with suppress(FileNotFoundError):
            obstore.delete(store.backend, f"{prefix}/_ARCHIVED.json")
        obstore.delete(store.backend, f"{prefix}/_VERSION.json")
        return
    for name in claim.files:
        for part in name.split("/"):
            _ = component(part)
    if candidate.action == Action.DELETE_ORPHAN:
        if str(claim.owner) != candidate.owner:
            raise ArtifactError(f"Upload owner changed: {prefix}")
        with suppress(FileNotFoundError):
            obstore.head(store.backend, f"{prefix}/_manifest.json")
            raise ArtifactError(f"Published artifact requires index recovery: {prefix}")
    else:
        manifest: Manifest = store.manifest(prefix)
        if (
            manifest.digest != candidate.digest
            or tuple(file.name for file in manifest.files) != claim.files
        ):
            raise ArtifactError(f"Payload metadata changed: {prefix}")
    for name in claim.files:
        with suppress(FileNotFoundError):
            obstore.delete(store.backend, f"{prefix}/{name}")
    if candidate.action != Action.DELETE_ORPHAN:
        completed: Reservation = claim.model_copy(
            update={"deleted_digest": candidate.digest}
        )
        obstore.put(
            store.backend,
            f"{prefix}/_VERSION.json",
            completed.model_dump_json().encode(),
        )
        obstore.delete(store.backend, f"{prefix}/_manifest.json")
    if candidate.action == Action.DELETE_ARCHIVED:
        obstore.delete(store.backend, f"{prefix}/_ARCHIVED.json")
    obstore.delete(store.backend, f"{prefix}/_VERSION.json")
