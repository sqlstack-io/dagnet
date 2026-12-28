"""Identify an opted-in computation independently of the run that requested it."""

import hashlib
import inspect
import json
from collections.abc import Callable, Mapping

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import RESULT_RUNTIME
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.typed_settings import typed_settings
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.main.stops_build import stops_build
from dagnet.provider.classes.provider import Provider
from dagnet.provider.classes.session import ProviderSession, shared_session
from dagnet.python_nodes.constants import CONTEXT_PARAMETER_NAMES
from dagnet.python_nodes.main.function_identity import function_identity


def result_key(
    *,
    store: BlobStore,
    function: Callable[..., object],
    version: ArtifactVersion,
    inputs: Mapping[str, ArtifactVersion],
    vars: dict[str, object],
    config_fingerprint: str,
) -> str | None:
    digests: dict[str, str] = {}
    for name, source in inputs.items():
        manifest: Manifest = store.manifest(version_prefix(source))
        if manifest.version != source or store.archive_marker(manifest) is not None:
            raise ArtifactError(f"Unavailable input: {name}")
        digests[name] = manifest.digest
    code: str = function_identity(function)
    providers: dict[str, object] = {}
    session: ProviderSession | None = shared_session.get()
    if session is not None:
        for parameter in inspect.signature(function).parameters.values():
            name: str = parameter.name
            if name not in session or parameter.kind in (
                inspect.Parameter.VAR_POSITIONAL, inspect.Parameter.VAR_KEYWORD
            ):
                continue
            if name in CONTEXT_PARAMETER_NAMES:
                return None
            try:
                provider: Provider = session.configured(name)
                settings: dict = {field: provider.__dict__[field] for field in type(provider).model_fields}
                providers[name] = (
                    function_identity(type(provider)),
                    typed_settings(settings),
                    typed_settings(provider.model_extra),
                    sorted(provider.model_fields_set),
                )
            except Exception as error:
                if stops_build(error):
                    raise
                return None
    content: bytes = json.dumps(
        [
            RESULT_RUNTIME,
            providers,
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
