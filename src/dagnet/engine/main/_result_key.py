"""Identify an opted-in computation independently of the run that requested it."""

import hashlib
import inspect
import json
from collections.abc import Callable, Mapping

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest


def result_key(
    *,
    store: BlobStore,
    function: Callable[..., object],
    version: ArtifactVersion,
    inputs: Mapping[str, ArtifactVersion],
    params: dict[str, object],
    config_fingerprint: str,
) -> str:
    digests: dict[str, str] = {}
    for name, source in inputs.items():
        manifest: Manifest = store.manifest(version_prefix(source))
        if manifest.version != source or store.archive_marker(manifest) is not None:
            raise ArtifactError(f"Unavailable input: {name}")
        digests[name] = manifest.digest
    module_lines, start = inspect.findsource(inspect.unwrap(function))
    content: bytes = json.dumps(
        [
            version.asset,
            version.partition,
            version.item,
            version.retention,
            hashlib.sha256("".join(module_lines).encode()).hexdigest(),
            start,
            digests,
            params,
            config_fingerprint,
        ],
        sort_keys=True,
        allow_nan=False,
        separators=(",", ":"),
    ).encode()
    return hashlib.sha256(content).hexdigest()
