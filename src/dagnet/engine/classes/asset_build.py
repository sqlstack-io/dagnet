"""Bind immutable versions to graph nodes before requesting worker execution."""

from collections.abc import Callable, Iterable, Set
from copy import deepcopy
from pathlib import Path
from queue import Empty, Queue
from time import monotonic
from uuid import UUID

from dagnet._native import BuildVerdicts, redact_diagnostic_text
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.constants import DEFAULT_SNAPSHOT
from dagnet.artifacts.exceptions import ArtifactError, MissingRebuiltInput
from dagnet.artifacts.main.version_prefix import version_prefix
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.classes.asset_identities import AssetIdentities
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.engine.classes.result_history import ResultHistory
from dagnet.engine.classes.dag_engine import DagEngine
from dagnet.engine.constants import CANCEL_GRACE_SECONDS
from dagnet.engine.classes.node_output import NodeOutput
from dagnet.engine.main.prepare_asset import prepare_asset
from dagnet.engine.main._outside_input import outside_input
from dagnet.engine.main._result_history import result_history
from dagnet.engine.main.stops_build import stops_build
from dagnet.engine.models import (
    EngineGraph,
    EngineLimits,
    NodeCompletion,
    PythonNodeSkipResult,
)
from dagnet.python_nodes.main.identity_pass import identity_pass
from dagnet.python_nodes.types import SkipMode
from dagnet.runtime.execution_limits.main.cancel_running_statements import (
    cancel_running_statements,
    termination,
)
from dagnet.runtime.execution_limits.main.current_build_deadline import (
    current_build_deadline,
)
from dagnet.runtime.execution_limits.main.running_step import running_step
from dagnet.runtime.execution_limits.models import ExecutionDeadline


class AssetBuild:
    def __init__(
        self,
        *,
        store: BlobStore,
        project: tuple[Path, str],
        history: ResultHistory | None,
        run_id: UUID,
        vars: dict[str, object],
        snapshot: str = DEFAULT_SNAPSHOT,
        upstream: dict[str, str],
        group_inputs: tuple[dict, Callable[..., dict]],
        on_node: Callable[..., None] = lambda *, key, status, error=None: None,
        isolated: Callable[..., ArtifactVersion | PythonNodeSkipResult] | None = None,
    ) -> None:
        self.on_node = on_node
        self.isolated = isolated
        self.store = store
        self.root, self.config_fingerprint = project
        self.history = history
        self.upstream = upstream
        claim, self.exchange_inputs = group_inputs
        self.member_versions: dict[str, str | None] = claim.get("member_versions", {})
        self.rebuild_inputs: bool = claim.get("rebuild_inputs", False)
        self.outside: list[str] | dict = claim.get("group_inputs", {})
        self.run_id = run_id
        self.snapshot = snapshot
        self.vars = vars
        self.pending: dict[
            str, Callable[[], ArtifactVersion | PythonNodeSkipResult]
        ] = {}
        self.results: dict[str, ArtifactVersion] = {}
        self.kept: dict[str, ArtifactVersion | None] = {}
        self.skipped: dict[str, PythonNodeSkipResult] = {}
        self.failures: dict[str, str] = {}

    def build(self, *, plan: AssetPlan, fail_fast: bool, concurrency: int) -> None:
        self.fail_fast = fail_fast
        self.verdicts = BuildVerdicts(
            list(plan.parents.items())
            + [(key, []) for key in self.upstream if key not in plan.parents]
        )
        for key, verdict in self.upstream.items():
            self.verdicts.record(key, verdict)
        self.plan = plan
        order: list[str] = plan.order
        self.selected = frozenset(order)
        self._bind_outside_inputs()
        slots: Queue[BlobStore] = Queue()
        concurrency = min(concurrency, max(1, len(order)))
        for _ in range(concurrency):
            slots.put(self.store)
        self.engine = DagEngine(
            host=self,
            runners=({"asset": self.execute}, lambda key: "asset"),
            slots=slots,
            recovery=self,
            graph=EngineGraph(self.selected, plan.successors.__getitem__),
            limits=EngineLimits(concurrency, {}, {}),
            claims=(None, str),
            failure=ArtifactError,
        )
        self.engine.start(
            waits={
                key: len(self.engine.selected.intersection(value))
                for key, value in plan.parents.items()
                if key in self.engine.selected
            },
            pass_through=frozenset(),
        )
        with identity_pass():
            recorded: dict[str, str] = {}
            if self.history is not None:
                outside: dict[str, ArtifactVersion] = {name: value for name, value in self.kept.items() if value}
                for child in order:
                    sources: dict[str, ArtifactVersion] = {
                        name: outside.pop(name) for name in plan.parents[child] if name in outside
                    }
                    if sources:
                        recorded.update(self.history.producers(child=child, sources=sources))
            self.identities = AssetIdentities(
                plan=plan, root=self.root, config=self.config_fingerprint, recorded=recorded
            )
            self.engine.seed(order)
            self.engine.run_concurrent()
        for key in order:
            if key not in self.engine.completed:
                self.record_skipped(key)

    def termination_requested(self) -> bool:
        return termination.is_set()

    def completion_wait(
        self, *, in_flight: Set[str], polling_claims: bool
    ) -> float | None:
        deadline: ExecutionDeadline | None = current_build_deadline()
        return None if deadline is None else deadline.remaining_seconds

    def settle_after_cancel(
        self,
        *,
        completions: Queue[NodeCompletion],
        in_flight: Set[str],
        finish: Callable[[str], None],
    ) -> bool:
        deadline: float = monotonic() + CANCEL_GRACE_SECONDS
        while in_flight:
            cancel_running_statements()
            for name in in_flight:
                if (
                    (scope := running_step(node=name))
                    and scope.ran_callbacks
                    and (end := scope.deadline())
                ):
                    deadline = max(deadline, end + 1)
            left: float = deadline - monotonic()
            if left <= 0:
                return True
            try:
                finish(completions.get(timeout=min(1, left)).key)
            except Empty:
                continue
        return False

    def _bind_group(self) -> None:
        if isinstance(self.outside, list):
            proposal: dict[str, str | None] = {}
            for key in self.outside:
                try:
                    bound: ArtifactVersion | None = self._bound_version(key.partition(":")[2])
                except (ArtifactError, OSError):
                    bound = None
                proposal[key] = version_prefix(bound) if bound else None
            first: str = f"asset:{self.plan.order[0]}" if self.plan.order else f"check:{self.plan.check_order[0]}"
            self.outside = self.exchange_inputs(key=first, proposal=proposal)
        for key, path in self.outside.items():
            if not path:
                raise ArtifactError(f"No readable publication for group input '{key}'. Build it first.")
            self.member_versions[key] = path

    def _bind_outside_inputs(self) -> None:
        if self.outside:
            self._bind_group()
        for key in (*self.plan.order, *self.plan.check_order):
            if self.holds(key):
                continue
            for name in self.plan.parents[key]:
                if name in self.selected or name in self.kept:
                    continue
                version: ArtifactVersion | None = self._bound_version(name)
                if version is not None:
                    self.kept[name] = version
                    continue
                if self.rebuild_inputs:
                    error: MissingRebuiltInput = MissingRebuiltInput(
                        f"The group retry cannot read its rebuilt result for '{name}'. "
                        "Start a new group run to rebuild the missing input."
                    )
                    kind: str = "check" if key in self.plan.checks else "asset"
                    self.on_node(key=f"{kind}:{key}", status="failed", error=error)
                    raise error
                both: str = f"{name} {key}" if key in self.plan.checks else f"+{key}"
                raise ArtifactError(f"Upstream asset '{name}' has no successful result to read. Build it first with 'dgn build {name}', or build both with 'dgn build {both}'.")

    def _bound_version(self, name: str) -> ArtifactVersion | None:
        key: str = f"asset:{name}"
        if key in self.member_versions or self.rebuild_inputs:
            path: str | None = self.member_versions.get(key)
            if not path:
                return None
            try:
                source: ArtifactVersion = self.store.manifest(path).version
            except FileNotFoundError:
                return None
            if source.asset != name or source.snapshot not in (self.snapshot, DEFAULT_SNAPSHOT):
                raise ArtifactError(f"Invalid upstream version for '{name}'")
            return outside_input(store=self.store, source=source, exact=True)
        return outside_input(store=self.store, source=ArtifactVersion(
            asset=name, run_id=self.run_id, retention=self.plan.assets[name].retention, snapshot=self.snapshot,
        ), exact=False)

    def pre_dispatch(self, key: str) -> bool:
        graph: str | None = self.identities.bind(name=key, parents=self.plan.parents[key])
        if graph is not None:
            self.identities.complete.add(key)
        task: ArtifactVersion | Callable[[], ArtifactVersion | PythonNodeSkipResult] = (
            prepare_asset(
                store=self.store,
                function=self.plan.functions[key],
                job_retry=self.plan.retries.get(key),
                version=ArtifactVersion(asset=key, run_id=self.run_id, retention=self.plan.assets[key].retention, snapshot=self.snapshot),
                inputs=self.inputs(key),
                config=(deepcopy(self.vars), self.config_fingerprint),
                evidence=(self.history, {**self.identities.definitions[key], "version_hash": graph}, self.identities.expected[key]),
                pinned=self.rebuild_inputs,
                isolated=self.isolated if key in self.plan.resources else None,
            )
        )
        if isinstance(task, ArtifactVersion):
            self.results[key] = task
            self.verdicts.record(key, "success")
            self.on_node(key=f"asset:{key}", status="success")
            return False
        self.pending[key] = task
        return True

    def inputs(self, key: str) -> dict[str, ArtifactVersion]:
        inputs: dict[str, ArtifactVersion] = {}
        for name in self.plan.parents[key]:
            if name in self.results:
                inputs[name] = self.results[name]
                continue
            if name not in self.kept:
                if self.rebuild_inputs:
                    continue
                source: ArtifactVersion = ArtifactVersion(
                    asset=name,
                    run_id=self.run_id,
                    retention=self.plan.assets[name].retention,
                    snapshot=self.snapshot,
                )
                history: tuple[Manifest, ...] = result_history(
                    store=self.store,
                    source=source,
                    limit=1,
                    exact=False,
                )
                self.kept[name] = history[0].version if history else None
            if version := self.kept[name]:
                if name not in self.selected and outside_input(
                    store=self.store, source=version, exact=True
                ) != version:
                    raise ArtifactError(f"Unavailable upstream asset '{name}'")
                inputs[name] = version
        return inputs

    def execute(
        self, *, key: str, slot: BlobStore
    ) -> ArtifactVersion | PythonNodeSkipResult | Exception:
        if key not in self.plan.resources or self.plan.assets[key].for_each:
            self.on_node(key=f"asset:{key}", status=None)
        try:
            with NodeOutput.scope(f"asset:{key}"):
                return self.pending.pop(key)()
        except Exception as error:
            if stops_build(error):
                raise
            return error

    def complete(
        self, *, key: str, result: ArtifactVersion | PythonNodeSkipResult | Exception
    ) -> None:
        if isinstance(result, Exception):
            self.failures[key] = redact_diagnostic_text(str(result))
            self.verdicts.record(key, "failed")
            if self.fail_fast:
                self.engine.stop = True
                self.engine.failure_stopped = True
        elif isinstance(result, PythonNodeSkipResult):
            self.identities.complete.discard(key)
            self.skipped[key] = result
            self.verdicts.record(key, result.mode)
        else:
            self.results[key] = result
            self.verdicts.record(key, "success")
        self.on_node(
            key=f"asset:{key}",
            error=result if isinstance(result, Exception) else None,
            status="failed"
            if isinstance(result, Exception)
            else "skipped"
            if isinstance(result, PythonNodeSkipResult)
            else "success",
        )
        self.engine.mark_complete(key)

    def usable(self, connection: BlobStore) -> BlobStore:
        return connection

    def holds(self, key: str) -> bool:
        return key in self.plan.off_target or self.verdicts.skip_node(key) is not None

    def record_skipped(self, key: str) -> None:
        reason: str = self.plan.off_target.get(key, "stopped after failure")
        mode: SkipMode = SkipMode.HARD
        if key not in self.plan.off_target and (skip := self.verdicts.skip_node(key)):
            reason, raw_mode, _ = skip
            mode = SkipMode(raw_mode)
        self.skipped[key] = PythonNodeSkipResult(reason=reason, mode=mode)
        self.verdicts.record(key, mode)

    def release_claims(self, keys: Iterable[str]) -> None:
        pass

    def scheduler_failure(
        self, *, step: str, error: Exception, key: str | None = None
    ) -> ArtifactError:
        return ArtifactError(f"{step}: {error}")
