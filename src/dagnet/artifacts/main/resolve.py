"""Resolve a published manifest without downloading file contents."""

import obstore

from dagnet.artifacts.classes.artifact_dir import ArtifactDir
from dagnet.artifacts.classes.artifact_file import ArtifactFile
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.component import component
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest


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
    manifest: Manifest = store.manifest(prefix)
    if manifest.version != version:
        raise ArtifactError(f"Manifest does not match version: {prefix}")
    files: dict[str, ArtifactFile] = {}
    for payload in manifest.files:
        if payload.name in files:
            raise ArtifactError(f"Duplicate payload: {payload.name}")
        files[payload.name] = ArtifactFile(source=(store, prefix, payload))
    if manifest.directory:
        return manifest.codec, ArtifactDir(uri=f"{store.uri}/{prefix}", files=files)
    (name,) = files
    return manifest.codec, files[component(name)]
