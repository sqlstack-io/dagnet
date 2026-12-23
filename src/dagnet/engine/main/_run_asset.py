"""Run a Python asset on a worker and return only its storage identity."""

from collections.abc import Callable, Mapping
from uuid import UUID

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import DEFAULT_SNAPSHOT
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.main._prepare_asset import prepare_asset
from dagnet.engine.models import PythonNodeSkipResult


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
    task: ArtifactVersion | Callable[[], ArtifactVersion | PythonNodeSkipResult] = (
        prepare_asset(
            store=store,
            function=function,
            run_id=run_id,
            inputs=inputs,
            item=item,
            vars=vars or {},
            config_fingerprint=config_fingerprint,
            reuse=reuse,
            snapshot=snapshot,
        )
    )
    return task if isinstance(task, ArtifactVersion) else task()
