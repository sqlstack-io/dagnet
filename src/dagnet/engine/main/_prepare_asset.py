"""Run a Python asset on a worker and return only its storage identity."""

from collections.abc import Callable, Mapping
from functools import partial
from pathlib import Path
from uuid import UUID

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.main._result_key import result_key
from dagnet.engine.main._reuse_result import reuse_result
from dagnet.engine.main.execute_asset import execute_asset
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition
from dagnet.resources.classes.local_pool import LocalPool
from dagnet.resources.main.launch_task import launch_task
from dagnet.resources.models import AssetTask, Resources


def prepare_asset(
    *,
    store: BlobStore,
    function: Callable[..., object],
    run_id: UUID,
    inputs: Mapping[str, ArtifactVersion],
    params: dict[str, object],
    config_fingerprint: str,
    no_cache: bool,
    worker: tuple[Path, Resources, LocalPool] | None = None,
    partition: tuple[tuple[str, str], ...] = (),
    item: str | None = None,
) -> ArtifactVersion | Callable[[], ArtifactVersion]:
    definition: AssetDefinition | None = read_asset_definition(function)
    if definition is None:
        raise ArtifactError("Expected an @asset function")
    version: ArtifactVersion = ArtifactVersion(
        asset=definition.name,
        run_id=run_id,
        retention=definition.retention,
        partition=partition,
        item=item,
    )
    resources: Resources | None = worker[1] if worker else None
    prefix: str = version_prefix(version)
    key: str | None = None
    if definition.cache and not no_cache:
        key = result_key(
            store=store,
            function=function,
            version=version,
            inputs=inputs,
            params=params,
            config_fingerprint=config_fingerprint
            if resources is None
            else config_fingerprint + ":" + resources.model_dump_json(),
        )
        reused: ArtifactVersion | None = reuse_result(
            store=store, requested=prefix, cache_key=key
        )
        if reused is not None:
            return reused
    if worker is not None:
        project, resources, pool = worker
        return partial(
            launch_task,
            pool=pool,
            task=AssetTask(
                project=project,
                uri=store.uri,
                database=store.index.database,
                cache=store.cache,
                inputs=dict(inputs),
                version=version,
                parameters=params,
                key=key,
                resources=resources,
            ),
        )
    return partial(
        execute_asset,
        resources=None,
        store=store,
        function=function,
        inputs=inputs,
        version=version,
        parameters=params,
        key=key,
    )
