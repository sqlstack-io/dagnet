"""Run a Python asset on a worker and return only its storage identity."""

from collections.abc import Callable, Mapping
from uuid import UUID

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import DEFAULT_SNAPSHOT
from dagnet.artifacts.models import ArtifactVersion
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.engine.main.prepare_asset import prepare_asset
from dagnet.engine.models import PythonNodeSkipResult
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition


def run_asset(
    *,
    store: BlobStore,
    function: Callable[..., object],
    run_id: UUID,
    inputs: Mapping[str, ArtifactVersion],
    item: str | None = None,
    vars: dict[str, object] | None = None,
    config_fingerprint: str = "",
    reuse: bool = False,
    snapshot: str = DEFAULT_SNAPSHOT,
) -> ArtifactVersion | PythonNodeSkipResult:
    definition: AssetDefinition | None = read_asset_definition(function)
    if definition is None:
        raise ArtifactError("Expected an @asset function")
    task: ArtifactVersion | Callable[[], ArtifactVersion | PythonNodeSkipResult] = (
        prepare_asset(
            store=store,
            function=function,
            version=ArtifactVersion(
                asset=definition.name,
                run_id=run_id,
                retention=definition.retention,
                item=item,
                snapshot=snapshot,
            ),
            inputs=inputs,
            vars=vars or {},
            config_fingerprint=config_fingerprint,
            reuse=reuse,
        )
    )
    return task if isinstance(task, ArtifactVersion) else task()
