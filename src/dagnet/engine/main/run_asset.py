"""Run a Python asset on a worker and return only its storage identity."""

from collections.abc import Callable, Mapping
from uuid import UUID

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.main._prepare_asset import prepare_asset


def run_asset(
    *,
    store: BlobStore,
    function: Callable[..., object],
    run_id: UUID,
    inputs: Mapping[str, ArtifactVersion],
    partition: tuple[tuple[str, str], ...] = (),
    item: str | None = None,
    params: dict[str, object] | None = None,
    config_fingerprint: str = "",
    no_cache: bool = False,
) -> ArtifactVersion:
    task: ArtifactVersion | Callable[[], ArtifactVersion] = prepare_asset(
        store=store,
        function=function,
        run_id=run_id,
        inputs=inputs,
        partition=partition,
        item=item,
        params=params or {},
        config_fingerprint=config_fingerprint,
        no_cache=no_cache,
    )
    return task if isinstance(task, ArtifactVersion) else task()
