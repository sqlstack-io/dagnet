"""Validate a producer's reads and publication before recording a reuse decision."""

from collections.abc import Mapping
from datetime import datetime

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.classes.input_reads import InputReads
from dagnet.engine.classes.result_history import ResultHistory
from dagnet.engine.main._outside_input import outside_input


def reuse_result(
    *, history: ResultHistory, version: ArtifactVersion, cache_key: str, graph: str,
    inputs: Mapping[str, ArtifactVersion], pinned: bool,
) -> tuple[ArtifactVersion, InputReads] | None:
    for row in history.candidates(version=version, key=cache_key, graph=graph):
        reads: InputReads = InputReads()
        try:
            if not reads.matches(
                store=history.store, inputs=inputs, recorded=row["inputs"], pinned=pinned
            ):
                continue
            manifest: Manifest = history.store.manifest(row["source_version"])
            if (
                manifest.digest != row["digest"]
                or manifest.committed_at != datetime.fromisoformat(row["committed_at"])
                or outside_input(store=history.store, source=manifest.version, exact=True) is None
            ):
                continue
        except (FileNotFoundError, ArtifactError, ValueError, TypeError, KeyError):
            continue
        history.record(
            version=version, manifest=manifest, key=cache_key, inputs=reads.requests,
            outcome={"status": "reused", "source_execution_id": row["execution_id"]},
            reason=history.reuse[version.asset],
        )
        return manifest.version, reads
    return None
