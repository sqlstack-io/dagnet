"""Recheck the approved plan under the writer lock before changing storage."""

from collections.abc import Callable
from datetime import UTC, datetime

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.janitor._helpers.execute import execute
from dagnet.janitor._helpers.plan import plan
from dagnet.janitor.models import Candidate, Policy


def run_janitor(
    *,
    store: BlobStore,
    policy: Policy,
    approve: Callable[[tuple[Candidate, ...]], bool],
    job: str | None = None,
) -> tuple[tuple[Candidate, ...], int]:
    if not policy.enabled:
        raise ArtifactError("Enable [janitor] enabled = true before running cleanup")
    with store.index.transaction() as db:
        preview: tuple[Candidate, ...] = tuple(
            plan(store=store, db=db, now=datetime.now(UTC), policy=policy)
        )
    if not preview or not approve(preview):
        return preview, 0
    with store.index.transaction() as db:
        now: datetime = datetime.now(UTC)
        if tuple(plan(store=store, db=db, now=now, policy=policy)) != preview:
            raise ArtifactError("Cleanup plan changed; preview again")
        try:
            for candidate in preview:
                with store.protect(candidate.prefix):
                    if store.pinned(candidate.prefix):
                        raise ArtifactError("Artifact was pinned; preview again")
                    execute(
                        store=store,
                        db=db,
                        candidate=candidate,
                        policy=policy,
                        now=now,
                        job=job,
                    )
        except BaseException:
            db.commit()
            raise
    return preview, len(preview)
