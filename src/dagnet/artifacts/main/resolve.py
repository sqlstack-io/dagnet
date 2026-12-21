"""Resolve a published manifest without downloading file contents."""

import json

import obstore

from dagnet.artifacts.main.component import component
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.classes.artifact_dir import ArtifactDir
from dagnet.artifacts.classes.artifact_file import ArtifactFile
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.models import ArtifactVersion, Payload


def resolve(
    *, store: BlobStore, version: ArtifactVersion
) -> tuple[str, ArtifactFile | ArtifactDir]:
    prefix: str = version_prefix(version)
    try:
        obstore.head(store.backend, f"{prefix}/_ARCHIVED.json")
    except FileNotFoundError:
        pass
    else:
        raise ArtifactError(f"Archived version: {prefix}")
    manifest: dict = json.loads(
        bytes(obstore.get(store.backend, f"{prefix}/_manifest.json").bytes())
    )
    files: dict[str, ArtifactFile] = {}
    for record in manifest["files"]:
        payload: Payload = Payload(**record)
        if payload.name in files:
            raise ArtifactError(f"Duplicate payload: {payload.name}")
        files[payload.name] = ArtifactFile(source=(store, prefix, payload))
    if manifest["directory"]:
        return manifest["codec"], ArtifactDir(uri=f"{store.uri}/{prefix}", files=files)
    (name,) = files
    return manifest["codec"], files[component(name)]
