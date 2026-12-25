"""Identify an opted-in computation independently of the run that requested it."""

import hashlib
import json
from collections.abc import Callable, Mapping

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.python_nodes.main.function_identity import function_identity


def result_key(
    *,
    store: BlobStore,
    function: Callable[..., object],
    version: ArtifactVersion,
    inputs: Mapping[str, ArtifactVersion],
    vars: dict[str, object],
    config_fingerprint: str,
) -> str:
    digests: dict[str, str] = {}
    for name, source in inputs.items():
        manifest: Manifest = store.manifest(version_prefix(source))
        if manifest.version != source or store.archive_marker(manifest) is not None:
            raise ArtifactError(f"Unavailable input: {name}")
        digests[name] = manifest.digest
    code: str = function_identity(function)
    content: bytes = json.dumps(
        [
            version.asset,
            version.partition,
            version.item,
            version.retention,
            code,
            digests,
            vars,
            config_fingerprint,
        ],
        sort_keys=True,
        allow_nan=False,
        separators=(",", ":"),
    ).encode()
    return hashlib.sha256(content).hexdigest()
