"""Resolve only the exact item versions named in the accepted fan-in artifact."""

import json
from dataclasses import replace
from uuid import UUID

from dagnet.artifacts.classes.artifact_file import ArtifactFile
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import DEFAULT_SNAPSHOT
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.resolve import resolve
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.runtime.asset_io.constants import WINNERS


def item_versions(*, store: BlobStore, version: ArtifactVersion) -> list[Manifest]:
    codec, handle = resolve(store=store, version=version)
    if codec != WINNERS or version.item is not None or not isinstance(handle, ArtifactFile):
        raise ArtifactError("Expected a runtime aggregate")
    with handle.open() as stream:
        entries: list = json.load(stream)
    winners: list[Manifest] = []
    seen: set[str] = set()
    for path, digest in entries:
        snapshot: str = path.partition("/")[0].partition("=")[2]
        if snapshot not in (version.snapshot, DEFAULT_SNAPSHOT):
            raise ArtifactError("Item belongs to another snapshot")
        run, _, tail = path.rpartition("/v=")[2].partition("/item=")
        key, _, claim = tail.partition("/claim=")
        source: ArtifactVersion = replace(version, snapshot=snapshot, run_id=UUID(run), item=key, claim=UUID(claim) if claim else None)
        if version_prefix(source) != path:
            raise ArtifactError("Item belongs to another version")
        manifest: Manifest = store.manifest(path)
        if (
            key in seen or manifest.codec == WINNERS
            or manifest.version != source or manifest.digest != digest
        ):
            raise ArtifactError("Invalid item result")
        seen.add(key)
        winners.append(manifest)
    return winners
