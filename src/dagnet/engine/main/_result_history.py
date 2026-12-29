"""Resolve committed versions for history and soft-skipped inputs."""

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest


def result_history(
    *, store: BlobStore, source: ArtifactVersion, limit: int, exact: bool = False
) -> tuple[Manifest, ...]:
    prefix: str = version_prefix(source)
    head, _, tail = prefix.partition("/v=")
    pattern: str = prefix if exact else f"{head}/v={'?' * 36}{tail[36:]}"
    with store.index.transaction() as db:
        rows: list[tuple[str]] = db.execute(
            """SELECT prefix FROM dgn_artifacts
               WHERE base=? AND status='committed' AND prefix GLOB ?
               ORDER BY committed_at DESC, prefix DESC LIMIT ?""",
            (store.uri, pattern, limit),
        ).fetchall()
    try:
        return tuple(store.manifest(key) for (key,) in rows)
    except FileNotFoundError:
        if exact:
            return ()
        raise
