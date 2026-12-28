"""Resolve relative file stores against the project's directory, not the task process's."""

import tomllib
from pathlib import Path
from urllib.parse import unquote

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError


def open_artifact_store(
    *, project: Path, target: str, cache: Path | None = None, config: dict | None = None
) -> BlobStore:
    if config is None:
        with project.open("rb") as stream:
            config = tomllib.load(stream)
    uri: str | None = config.get("targets", {}).get(target, {}).get("artifact_store")
    if not isinstance(uri, str) or not uri:
        raise ArtifactError(f"Set artifact_store under [targets.{target}]")
    root: Path = project.resolve().parent
    if uri.startswith("file://"):
        location: str = unquote(uri.removeprefix("file://"))
        if not location:
            raise ArtifactError("Expected a directory after file://")
        uri = (root / location).resolve().as_uri()
    state: Path = root / ".dagnet"
    return BlobStore(
        uri=uri, cache=cache or state / "cache", database=state / "control.db"
    )
