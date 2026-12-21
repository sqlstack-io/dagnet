"""Bind immutable versions to graph nodes before requesting worker execution."""

from collections.abc import Callable, Iterable, Set
from contextlib import nullcontext
from copy import deepcopy
from pathlib import Path
from queue import Queue
from uuid import UUID

from filelock import FileLock

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.engine.classes.dag_engine import DagEngine
from dagnet.engine.main._prepare_asset import prepare_asset
from dagnet.engine.models import EngineGraph, EngineLimits, NodeCompletion
from dagnet.resources.classes.local_pool import LocalPool
from dagnet.resources.constants import MAX_PROCESSES
from dagnet.resources.main.local_capacity import local_capacity


class AssetBuild:
    def __init__(
        self,
        *,
        store: BlobStore,
        project: Path,
        run_id: UUID,
        params: dict[str, object],
        config_fingerprint: str,
        no_cache: bool,
    ) -> None:
        self.store = store
        self.project = project
        self.run_id = run_id
        self.params = params
        self.config_fingerprint = config_fingerprint
        self.no_cache = no_cache
        self.pending: dict[str, Callable[[], ArtifactVersion]] = {}
        self.results: dict[str, ArtifactVersion] = {}

    def build(self, selection: AssetPlan) -> None:
        self.functions = selection.functions
        self.parents = {name: selection.parents[name] for name in selection.order}
        self.requests = selection.requests
        successors: dict[str, list[str]] = {name: [] for name in selection.order}
        for name, parents in self.parents.items():
            for parent in parents:
                if parent not in successors:
                    raise ArtifactError(
                        f"Include upstream dependency {parent} with +{name}"
                    )
                successors[parent].append(name)
        sized: int = sum(plan.after is not None for plan in self.requests.values())
        if sized:
            self.pool = LocalPool(self.project)
            for name, plan in self.requests.items():
                if plan.after is not None:
                    local_capacity(
                        name=name, request=plan.after, plugins=self.pool.plugins
                    )
        in_process: dict[str, tuple[str, ...]] = {
            name: ("local",)
            for name, plan in self.requests.items()
            if plan.after is None
        }
        limit: int = min(sized + bool(in_process), MAX_PROCESSES)
        slots: Queue[BlobStore] = Queue()
        for _ in range(limit):
            slots.put(self.store)
        self.engine = DagEngine(
            host=self,
            runners=({"asset": self.execute}, lambda key: "asset"),
            slots=slots,
            recovery=self,
            graph=EngineGraph(frozenset(selection.order), successors.__getitem__),
            limits=EngineLimits(limit, {"local": 1} if in_process else {}, in_process),
            claims=(None, str),
            failure=ArtifactError,
        )
        self.engine.start(
            waits={key: len(value) for key, value in self.parents.items()},
            pass_through=frozenset(),
        )
        self.engine.seed(selection.order)
        with (
            FileLock(self.store.index.database.with_suffix(".worker.lock"))
            if sized
            else nullcontext()
        ):
            if limit == 1:
                self.engine.run_serial()
            else:
                self.engine.run_concurrent()

    def completion_wait(self, *, in_flight: Set[str], polling_claims: bool) -> float:
        return 0.5

    def termination_requested(self) -> bool:
        return False

    def settle_after_cancel(
        self,
        *,
        completions: Queue[NodeCompletion[str, ArtifactVersion]],
        in_flight: Set[str],
        finish: Callable[[str], None],
    ) -> bool:
        self.pool.cancelled.set()
        return False

    def pre_dispatch(self, key: str) -> bool:
        task: ArtifactVersion | Callable[[], ArtifactVersion] = prepare_asset(
            store=self.store,
            function=self.functions[key],
            worker=(self.project, request, self.pool)
            if (request := self.requests[key].after)
            else None,
            run_id=self.run_id,
            inputs={name: self.results[name] for name in self.parents[key]},
            params=deepcopy(self.params),
            config_fingerprint=self.config_fingerprint,
            no_cache=self.no_cache,
        )
        if isinstance(task, ArtifactVersion):
            self.results[key] = task
            return False
        self.pending[key] = task
        return True

    def execute(self, *, key: str, slot: BlobStore) -> ArtifactVersion:
        return self.pending.pop(key)()

    def complete(self, *, key: str, result: ArtifactVersion) -> None:
        self.results[key] = result
        self.engine.mark_complete(key)

    def usable(self, connection: BlobStore) -> BlobStore:
        return connection

    def holds(self, key: str) -> bool:
        return False

    def release_claims(self, keys: Iterable[str]) -> None:
        pass

    def scheduler_failure(
        self, *, step: str, error: Exception, key: str | None = None
    ) -> ArtifactError:
        return ArtifactError(f"{step}: {error}")
