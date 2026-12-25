"""Identify an opted-in computation independently of the run that requested it."""

import hashlib
import inspect
import json
from collections.abc import Callable, Mapping
from pathlib import Path

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.python_nodes._helpers.identity_closure import node_project_dir
from dagnet.python_nodes.main.python_identity import python_identity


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
    code: str = code_identity(function)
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


def code_identity(function: Callable[..., object]) -> str:
    """`function`'s identity: its own file and every first-party module it reaches, as the compile hashes a node."""
    path: str | None = inspect.getsourcefile(inspect.unwrap(function))
    if path is None:
        raise ArtifactError("A cached asset needs its source file")
    return python_identity(
        node_type="asset",
        node_name=function.__name__,
        function=function,
        project_dir=node_project_dir(Path(path).resolve()),
        decorator_config={},
    ).version_hash
