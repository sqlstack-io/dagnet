"""Run a Python asset on a worker and return only its storage identity."""

from collections.abc import Callable, Mapping
from contextlib import ExitStack
from functools import partial
from pathlib import Path
from tempfile import TemporaryDirectory
from uuid import UUID

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.classes.asset_context import AssetContext
from dagnet.engine.main._result_key import result_key
from dagnet.engine.main._reuse_result import reuse_result
from dagnet.engine.models import PythonNodeResult
from dagnet.provider.main.runtime import invoke_with_providers
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition
from dagnet.runtime.asset_io.main.save_output import save_output


def prepare_asset(
    *,
    store: BlobStore,
    function: Callable[..., object],
    run_id: UUID,
    inputs: Mapping[str, ArtifactVersion],
    vars: dict[str, object],
    config_fingerprint: str,
    reuse: bool,
    item: str | None = None,
) -> ArtifactVersion | Callable[[], ArtifactVersion]:
    definition: AssetDefinition | None = read_asset_definition(function)
    if definition is None:
        raise ArtifactError("Expected an @asset function")
    version: ArtifactVersion = ArtifactVersion(
        asset=definition.name,
        run_id=run_id,
        retention=definition.retention,
        item=item,
    )
    prefix: str = version_prefix(version)
    key: str | None = None
    if definition.cache:
        key = result_key(
            store=store,
            function=function,
            version=version,
            inputs=inputs,
            vars=vars,
            config_fingerprint=config_fingerprint,
        )
    if reuse and key is not None:
        reused: ArtifactVersion | None = reuse_result(
            store=store, requested=prefix, cache_key=key
        )
        if reused is not None:
            return reused
    return partial(
        _execute,
        store=store,
        function=function,
        inputs=inputs,
        version=version,
        vars=vars,
        key=key,
    )


def _execute(
    *,
    store: BlobStore,
    function: Callable[..., object],
    inputs: Mapping[str, ArtifactVersion],
    version: ArtifactVersion,
    vars: dict[str, object],
    key: str | None,
) -> ArtifactVersion:
    prefix: str = version_prefix(version)
    with TemporaryDirectory() as root, ExitStack() as downloads:
        context: AssetContext = AssetContext(
            root=Path(root), vars=vars, store=store, inputs=inputs, downloads=downloads
        )
        value: object = invoke_with_providers(
            function=function, context=context, providers=context.providers
        )
        result: PythonNodeResult = (
            value
            if isinstance(value, PythonNodeResult)
            else context.result(payload=value)
        )
        _ = save_output(
            store=store,
            version=version,
            value=result.payload,
            metadata=result.metadata,
            materialized=result.materialized,
        )
    with store.index.transaction() as db:
        db.execute(
            """
            INSERT INTO dgn_asset_results(base,requested,source,cache_key,digest,cached)
            SELECT base,prefix,prefix,?,digest,0 FROM dgn_artifacts WHERE base=? AND prefix=?
            """,
            (key, store.uri, prefix),
        )
    return version
