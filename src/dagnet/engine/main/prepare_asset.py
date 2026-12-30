"""Run a Python asset on a worker and return only its storage identity."""

from collections.abc import Callable, Mapping
from contextlib import ExitStack
from functools import partial
from pathlib import Path
from tempfile import TemporaryDirectory

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.classes.asset_context import AssetContext
from dagnet.engine.constants import CANCEL_GRACE_SECONDS
from dagnet.engine.main._invoke_asset import invoke_asset
from dagnet.engine.main._result_key import result_key
from dagnet.engine.main._reuse_result import reuse_result
from dagnet.engine.models import PythonNodeResult, PythonNodeSkipResult
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition, RetryPolicy
from dagnet.resources.models import LeasedResources
from dagnet.runtime.asset_io.main.save_output import save_output
from dagnet.runtime.execution_limits.classes.cancel_scope import CancelScope
from dagnet.runtime.execution_limits.main.enforce_execution_deadline import (
    enforce_execution_deadline,
)
from dagnet.runtime.execution_limits.main.running_step_scope import running_step_scope
from dagnet.runtime.observability.classes.resource_attempt_lifecycle import (
    ResourceAttemptLifecycle,
)


def prepare_asset(
    *,
    store: BlobStore,
    function: Callable[..., object],
    version: ArtifactVersion,
    inputs: Mapping[str, ArtifactVersion],
    config: tuple[dict[str, object], str],
    reuse: bool,
    job_retry: tuple[int, int] | None = None,
    pinned: bool = False,
    resources: LeasedResources = LeasedResources(),
    isolated: Callable[..., ArtifactVersion | PythonNodeSkipResult] | None = None,
) -> ArtifactVersion | Callable[[], ArtifactVersion | PythonNodeSkipResult]:
    vars, config_fingerprint = config
    definition: AssetDefinition | None = read_asset_definition(function)
    if definition is None:
        raise ArtifactError("Expected an @asset function")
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
            store=store, requested=prefix, cache_key=key, snapshot=version.snapshot
        )
        if reused is not None:
            return reused
    if isolated is not None:
        return partial(
            isolated,
            store=store,
            job_retry=job_retry,
            cache_key=key,
            version=version,
            inputs=inputs,
            pinned=pinned,
            vars=vars,
            config_fingerprint=config_fingerprint,
        )
    retry: RetryPolicy | None = definition.retry
    if retry is None and job_retry is not None:
        retry = RetryPolicy(
            max_attempts=job_retry[0],
            initial_delay_seconds=job_retry[1],
            backoff_multiplier=1,
            max_delay_seconds=None,
            jitter=False,
        )
    return partial(
        _execute,
        resources=resources,
        store=store,
        function=function,
        inputs=inputs,
        pinned=pinned,
        version=version,
        vars=vars,
        key=key,
        retry=retry,
        grace=definition.cancel_grace_seconds or CANCEL_GRACE_SECONDS,
    )


def _execute(
    *,
    resources: LeasedResources,
    store: BlobStore,
    function: Callable[..., object],
    inputs: Mapping[str, ArtifactVersion],
    pinned: bool,
    version: ArtifactVersion,
    vars: dict[str, object],
    key: str | None,
    retry: RetryPolicy | None,
    grace: float,
) -> ArtifactVersion | PythonNodeSkipResult:
    with ResourceAttemptLifecycle(
        resource_id=f"asset:{version.asset}",
        resource_kind="asset",
        resource_name=version.asset,
        run_id=str(version.run_id),
    ) as lifecycle:
        with TemporaryDirectory() as root, ExitStack() as downloads:
            scope: CancelScope = CancelScope(node=version.asset, grace_seconds=grace)

            def new_context(attempt: int) -> AssetContext:
                directory: Path = Path(root) / str(attempt)
                directory.mkdir()
                return AssetContext(
                    root=directory,
                    resources=resources,
                    cancel_scope=scope,
                    vars=vars,
                    store=store,
                    inputs=inputs,
                    pinned=pinned,
                    downloads=downloads,
                )

            with running_step_scope(scope=scope):
                try:
                    value: object = invoke_asset(
                        function=function, new_context=new_context, retry=retry
                    )
                finally:
                    if scope.cancelled:
                        scope.settle()
                enforce_execution_deadline()
                if scope.cancelled:
                    raise KeyboardInterrupt
            if isinstance(value, PythonNodeSkipResult):
                lifecycle.skipped(skip_code="explicit", skip_mode=value.mode)
                return value
            result: PythonNodeResult = (
                value
                if isinstance(value, PythonNodeResult)
                else PythonNodeResult(payload=value)
            )
            _ = save_output(
                store=store,
                version=version,
                value=result.payload,
                metadata=result.metadata,
                materialized=result.materialized,
            )
        if store.upload_owner is None:
            store.index.record_result(version=version, key=key)
        return version
