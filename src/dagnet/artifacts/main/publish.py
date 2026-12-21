"""Reserve a version before uploading, then publish its manifest last."""

import json
from dataclasses import asdict
from pathlib import Path

import obstore

from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts._helpers.sources import sources
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.models import ArtifactVersion, Payload


def publish(
    *, store: BlobStore, version: ArtifactVersion, path: Path, codec: str
) -> str:
    """Leave ambiguous manifest writes for reconciliation: readers may already see them."""
    prefix: str = version_prefix(version)
    files: dict[str, Path] = sources(path)
    claim: str = f"{prefix}/_VERSION.json"
    metadata: bytes = json.dumps(
        {"retention": version.retention, "files": list(files)}
    ).encode()
    obstore.put(store.backend, claim, metadata, mode="create")
    uploaded: list[Payload] = []
    try:
        for name, source in files.items():
            uploaded.append(store.upload(prefix=prefix, name=name, source=source))
    except BaseException:
        for payload in uploaded:
            obstore.delete(store.backend, f"{prefix}/{payload.name}")
        obstore.delete(store.backend, claim)
        raise
    manifest: bytes = json.dumps(
        {
            "codec": codec,
            "directory": path.is_dir(),
            "files": [asdict(p) for p in uploaded],
        }
    ).encode()
    obstore.put(store.backend, f"{prefix}/_manifest.json", manifest, mode="create")
    return f"{store.uri}/{prefix}"
