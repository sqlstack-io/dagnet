"""Consider metadata first. Never list the store during ordinary cleanup."""

from datetime import datetime
from fnmatch import fnmatchcase
from sqlite3 import Connection, Row

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import TRANSIENT
from dagnet.artifacts.models import ArchiveMarker, Manifest
from dagnet.janitor.constants import TERMINAL_FAILURES, UPLOADING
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
        if row["status"] != UPLOADING and not prefix.startswith(f"{TRANSIENT}/"):
            protected = key not in latest
            if row["archived_at"] is None:
                latest.add(key)
        if (
            protected
            or row["pinned"]
            or any(fnmatchcase(prefix, pattern) for pattern in policy.exclude_patterns)
        ):
            continue
        action: Action | None = _action(store=store, row=row, now=now)
        if action is not None:
            actions.append(
                Candidate(
                    prefix=prefix, action=action, digest=row["digest"], size=row["size"]
                )
            )
    return actions


def _action(*, store: BlobStore, row: Row, now: datetime) -> Action | None:
    prefix: str = row["prefix"]
    if row["status"] == UPLOADING:
        return Action.DELETE_ORPHAN if row["task_status"] in TERMINAL_FAILURES else None
    if not row["expires_at"] or datetime.fromisoformat(row["expires_at"]) > now:
        return None
    manifest: Manifest = store.manifest(prefix)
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
        return Action.ARCHIVE if row["archived_at"] is None else None
    if (
        marker.delete_after <= now
        and marker.archived_at.isoformat() == row["archived_at"]
    ):
        return Action.DELETE_ARCHIVED
    return None
