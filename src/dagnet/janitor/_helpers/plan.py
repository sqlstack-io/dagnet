"""Consider metadata first. Never list the store during ordinary cleanup."""

from datetime import datetime, timedelta
from fnmatch import fnmatchcase
from sqlite3 import Connection, Row
from uuid import UUID

import obstore

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import TRANSIENT
from dagnet.artifacts.models import ArchiveMarker, Manifest, Reservation
from dagnet.janitor.constants import UPLOADING
from dagnet.janitor.models import Candidate, Policy
from dagnet.janitor.types import Action


def plan(
    *, store: BlobStore, db: Connection, policy: Policy, now: datetime
) -> list[Candidate]:
    if not policy.enabled:
        return []
    rows: list[Row] = db.execute(
        "SELECT * FROM dgn_artifacts WHERE base=? AND status!='deleted' ORDER BY prefix DESC",
        (store.uri,),
    ).fetchall()
    latest: set[tuple[str, str]] = set()
    actions: list[Candidate] = []
    for row in rows:
        prefix: str = row["prefix"]
        group, _, tail = prefix.partition("/v=")
        key: tuple[str, str] = (group, tail.partition("/")[2])
        protected: bool = False
        if row["status"] != UPLOADING and prefix.split("/", 2)[1] != TRANSIENT:
            protected = key not in latest
            if row["archived_at"] is None:
                latest.add(key)
        inside: str = prefix.split("/", 1)[1]
        if protected or any(
            fnmatchcase(prefix, pattern) or fnmatchcase(inside, pattern)
            for pattern in policy.exclude_patterns
        ):
            continue
        action: Action | None = _action(store=store, row=row, now=now, policy=policy)
        if action is not None and not store.pinned(prefix):
            actions.append(
                Candidate(
                    prefix=prefix,
                    action=action,
                    digest=row["digest"],
                    size=row["size"],
                    owner=row["owner"],
                )
            )
    return actions


def _action(
    *, store: BlobStore, row: Row, now: datetime, policy: Policy
) -> Action | None:
    prefix: str = row["prefix"]
    if row["status"] == UPLOADING:
        if not store.index.lost(UUID(row["owner"])):
            return None
        try:
            obstore.head(store.backend, f"{prefix}/_manifest.json")
        except FileNotFoundError:
            reservation: Reservation | None = store.reservation(prefix)
            if reservation is None or str(reservation.owner) == row["owner"]:
                return Action.DELETE_ORPHAN
        return None
    if not row["expires_at"] or datetime.fromisoformat(row["expires_at"]) > now:
        return None
    try:
        manifest: Manifest = store.manifest(prefix)
    except FileNotFoundError:
        claim: Reservation | None = store.reservation(prefix)
        if claim is None or claim.deleted_digest == row["digest"]:
            return Action.FINISH_DELETE
        return None
    if (
        manifest.digest != row["digest"]
        or not manifest.expires_at
        or manifest.expires_at > now
    ):
        return None
    if manifest.version.retention == TRANSIENT:
        return Action.DELETE_TRANSIENT
    marker: ArchiveMarker | None = store.archive_marker(manifest)
    if marker is None:
        if manifest.committed_at + timedelta(days=policy.retention_days) > now:
            return None
        return Action.ARCHIVE if row["archived_at"] is None else None
    if (
        marker.delete_after <= now
        and marker.archived_at.isoformat() == row["archived_at"]
    ):
        return Action.DELETE_ARCHIVED
    return None
