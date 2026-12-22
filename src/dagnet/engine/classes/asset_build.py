"""Bind immutable versions to graph nodes before requesting worker execution."""

from collections.abc import Callable, Iterable
from copy import deepcopy
from queue import Queue
from uuid import UUID

from dagnet._native import BuildVerdicts, redact_diagnostic_text
from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.models import ArtifactVersion, Manifest
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.engine.classes.dag_engine import DagEngine
from dagnet.engine.main._prepare_asset import prepare_asset
from dagnet.engine.main._result_history import result_history
from dagnet.engine.main.stops_build import stops_build
from dagnet.engine.models import EngineGraph, EngineLimits, PythonNodeSkipResult
from dagnet.python_nodes.types import SkipMode


class AssetBuild:
    def __init__(
        self,
        *,
        store: BlobStore,
        run_id: UUID,
        vars: dict[str, object],
        config_fingerprint: str,
        reuse: bool,
    ) -> None:
        self.store = store
        self.run_id = run_id
        self.vars = vars
        self.config_fingerprint = config_fingerprint
        self.reuse = reuse
        self.pending: dict[
            str, Callable[[], ArtifactVersion | PythonNodeSkipResult]
        ] = {}
        self.results: dict[str, ArtifactVersion] = {}
        self.kept: dict[str, ArtifactVersion | None] = {}
        self.skipped: dict[str, PythonNodeSkipResult] = {}
        self.failures: dict[str, str] = {}

    def build(self, *, plan: AssetPlan, fail_fast: bool) -> None:
        self.fail_fast = fail_fast
        self.verdicts = BuildVerdicts(list(plan.parents.items()))
        self.plan = plan
        order: list[str] = plan.order
        slots: Queue[BlobStore] = Queue()
        slots.put(self.store)
        self.engine = DagEngine(
            host=self,
            runners=({"asset": self.execute}, lambda key: "asset"),
            slots=slots,
            recovery=self,
            graph=EngineGraph(frozenset(order), plan.successors.__getitem__),
            limits=EngineLimits(1, {}, {}),
            claims=(None, str),
            failure=ArtifactError,
        )
        self.engine.start(
            waits={
                key: len(value)
                for key, value in plan.parents.items()
                if key in self.engine.selected
            },
            pass_through=frozenset(),
        )
        self.engine.seed(order)
        self.engine.run_serial()
        for key in order:
            if key not in self.engine.completed:
                self.record_skipped(key)

    def pre_dispatch(self, key: str) -> bool:
        task: ArtifactVersion | Callable[[], ArtifactVersion | PythonNodeSkipResult] = (
            prepare_asset(
                store=self.store,
                function=self.plan.functions[key],
                run_id=self.run_id,
                inputs=self.inputs(key),
                vars=deepcopy(self.vars),
                config_fingerprint=self.config_fingerprint,
                reuse=self.reuse,
            )
        )
        if isinstance(task, ArtifactVersion):
            self.results[key] = task
            self.verdicts.record(key, "success")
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
                source: ArtifactVersion = ArtifactVersion(
                    asset=name,
                    run_id=self.run_id,
                    retention=self.plan.assets[name].retention,
                )
                history: tuple[Manifest, ...] = result_history(
                    store=self.store, source=source, limit=1
                )
                self.kept[name] = history[0].version if history else None
            if version := self.kept[name]:
                inputs[name] = version
        return inputs

    def execute(
        self, *, key: str, slot: BlobStore
    ) -> ArtifactVersion | PythonNodeSkipResult | Exception:
        try:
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
            self.skipped[key] = result
            self.verdicts.record(key, result.mode)
        else:
            self.results[key] = result
            self.verdicts.record(key, "success")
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
