"""Run a Python asset on a worker and return only its storage identity."""

import hashlib
import json
from collections.abc import Callable, Mapping
from contextlib import ExitStack
from dataclasses import replace
from functools import partial
from pathlib import Path
from tempfile import TemporaryDirectory

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.publish import publish as publish_file
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.classes.asset_context import AssetContext
from dagnet.engine.classes.input_reads import InputReads
from dagnet.engine.classes.node_output import NodeOutput
from dagnet.engine.classes.result_history import ResultHistory
from dagnet.engine.main._invoke_asset import invoke_asset
from dagnet.engine.main._result_key import result_key
from dagnet.engine.main._reuse_result import reuse_result
from dagnet.engine.models import PythonNodeResult, PythonNodeSkipResult
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition, Discovered, RetryPolicy
from dagnet.resources.models import LeasedResources
from dagnet.runtime.asset_io.constants import WINNERS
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
    evidence: tuple[ResultHistory | None, dict | None, str | None] = (None, None, None),
    job_retry: tuple[int, int] | None = None,
    pinned: bool = False,
    child: tuple[LeasedResources, InputReads] | None = None,
    isolated: Callable[..., ArtifactVersion | PythonNodeSkipResult] | None = None,
) -> ArtifactVersion | Callable[[], ArtifactVersion | PythonNodeSkipResult]:
    vars, config_fingerprint = config
    history, identity, expected = evidence
    definition: AssetDefinition | None = read_asset_definition(function)
    if definition is None:
        raise ArtifactError("Expected an @asset function")
    graph: str | None = identity and identity["version_hash"]
    key: str | None = None
    if definition.cache and graph is not None:
        key = result_key(
            store=store,
            function=function,
            version=version,
            inputs=inputs,
            vars=vars,
            graph=graph,
        )
    if history is not None and version.asset in history.reuse and graph is not None and graph == expected and key is not None:
        reused: tuple[ArtifactVersion, InputReads] | None = reuse_result(
            history=history, version=version, cache_key=key, graph=graph,
            inputs=inputs, pinned=pinned,
        )
        if reused is not None:
            return reused[0]
    resources, observations = child or (LeasedResources(), InputReads())
    producer: str | None = getattr(function, "__dagnet_runtime_producer__", None)
    operation: partial
    if isolated is not None:
        operation = partial(
            isolated,
            reads=observations,
            store=store,
            job_retry=job_retry,
            version=version,
            inputs=inputs,
            pinned=pinned,
            vars=vars,
            config_fingerprint=config_fingerprint,
        )
    else:
        item_args: dict[str, object] | None = None
        if producer and version.item is not None:
            batch: Discovered = observations.items(store=store, source=inputs[producer])
            item_args = next((dict(item.args) for item in batch.items if item.id == version.item), None)
            if item_args is None:
                raise ArtifactError(f"Unknown item {version.item} from {producer}")
        operation = partial(
            _execute,
            resources=resources,
            store=store,
            invocation=(function, item_args),
            inputs=inputs,
            pinned=pinned,
            version=version,
            vars=vars,
            reads=observations,
            retry=definition.retry or job_retry,
            grace=definition.cancel_grace_seconds or NodeOutput.grace.get(),
        )

    def publish() -> ArtifactVersion | PythonNodeSkipResult:
        result: ArtifactVersion | PythonNodeSkipResult
        if producer and version.item is None:
            if history is None or history.exchange is not None or identity is None:
                raise ArtifactError("Runtime expansion requires the owning scheduler")
            result = _local_items(
                history=history, source=inputs[producer], version=version,
                task=(operation, function), identity=identity, reads=observations,
                lookup=(key, expected, inputs, pinned),
            )
        else:
            result = operation()
        if isinstance(result, ArtifactVersion) and history is not None and identity is not None:
            history.record(
                version=version,
                key=key if observations.reusable else None, inputs=observations.requests,
                outcome={"status": "built", **identity}, reason="build",
            )
        return result

    return publish


def _local_items(
    *, history: ResultHistory, source: ArtifactVersion, version: ArtifactVersion,
    task: tuple[partial, Callable[..., object]], identity: dict, reads: InputReads,
    lookup: tuple[str | None, str | None, Mapping[str, ArtifactVersion], bool],
) -> ArtifactVersion:
    operation, function = task
    key, expected, inputs, pinned = lookup
    store: BlobStore = history.store
    batch: Discovered = reads.items(store=store, source=source)
    winners: list[tuple[str, str]] = []
    for item in batch.items:
        current: ArtifactVersion = replace(version, item=item.id)
        item_key: str | None = hashlib.sha256(f"{key}\n{item.id}".encode()).hexdigest() if key else None
        if item_key and expected and expected == identity["version_hash"] and version.asset in history.reuse:
            hit: tuple[ArtifactVersion, InputReads] | None = reuse_result(
                history=history, version=current, cache_key=item_key, graph=expected,
                inputs=inputs, pinned=pinned,
            )
            if hit is not None:
                previous: str = version_prefix(hit[0])
                winners.append((previous, store.manifest(previous).digest))
                reads.include(hit[1])
                continue
        observed: InputReads = InputReads()
        observed.requests[source.asset] = {**reads.requests[source.asset]}
        result: object = operation(version=current, reads=observed, invocation=(function, dict(item.args)))
        if result != current:
            raise ArtifactError(f"Missing result for {version.asset}[{item.id}]")
        path: str = version_prefix(current)
        history.record(version=current, key=item_key if observed.reusable else None, inputs=observed.requests,
                       outcome={"status": "built", **identity}, reason="build")
        winners.append((path, store.manifest(path).digest))
        reads.include(observed)
    with TemporaryDirectory() as directory:
        index: Path = Path(directory) / "items.json"
        index.write_bytes(json.dumps(winners, separators=(",", ":")).encode())
        _ = publish_file(store=store, version=version, path=index, codec=WINNERS)
    return version


def _execute(
    *,
    resources: LeasedResources,
    store: BlobStore,
    invocation: tuple[Callable[..., object], dict[str, object] | None],
    inputs: Mapping[str, ArtifactVersion],
    pinned: bool,
    version: ArtifactVersion,
    vars: dict[str, object],
    reads: InputReads,
    retry: RetryPolicy | tuple[int, int] | None,
    grace: float,
) -> ArtifactVersion | PythonNodeSkipResult:
    function, item_args = invocation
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
                context: AssetContext = AssetContext(
                    root=directory,
                    resources=resources,
                    cancel_scope=scope,
                    vars=vars,
                    store=store,
                    inputs=inputs,
                    pinned=pinned,
                    downloads=downloads,
                )
                reads.attempt(attempt)
                context.reads = reads
                return context

            with running_step_scope(scope=scope):
                try:
                    value: object = invoke_asset(
                        function=function, new_context=new_context, retry=retry, scope=scope,
                        item_args=item_args,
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
        return version
