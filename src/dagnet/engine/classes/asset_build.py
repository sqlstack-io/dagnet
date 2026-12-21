"""Bind immutable versions to graph nodes before requesting worker execution."""

from collections.abc import Callable, Iterable, Set
from contextlib import nullcontext
from copy import deepcopy
from graphlib import TopologicalSorter
from pathlib import Path
from queue import Queue
from uuid import UUID

from filelock import FileLock

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.classes.asset_selection import AssetSelection
from dagnet.engine.classes.dag_engine import DagEngine
from dagnet.engine.main._prepare_asset import prepare_asset
from dagnet.engine.models import EngineGraph, EngineLimits, NodeCompletion
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.models import AssetDefinition
from dagnet.resources.classes.local_pool import LocalPool
from dagnet.resources.constants import MAX_PROCESSES
from dagnet.resources.main.local_capacity import local_capacity
from dagnet.resources.main.plan_resources import plan_resources
from dagnet.resources.models import ResourcePlan, Resources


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
        self.functions: dict[str, Callable[..., object]] = {}
        self.parents: dict[str, list[str]] = {}
        self.pending: dict[str, Callable[[], ArtifactVersion]] = {}
        self.results: dict[str, ArtifactVersion] = {}

    def plan(
        self,
        *,
        functions: Iterable[Callable[..., object]],
        selection: str | None,
        profiles: dict[str, Resources],
        overrides: list[str],
    ) -> dict[str, ResourcePlan]:
        definitions: dict[str, AssetDefinition] = {}
        for function in functions:
            definition: AssetDefinition | None = read_asset_definition(function)
            if definition is None:
                continue
            name: str = definition.name
            if name in self.functions or definition.for_each or definition.targets:
                raise ArtifactError(f"Duplicate or non-static asset: {name}")
            self.functions[name] = function
            definitions[name] = definition
            self.parents[name] = []
            for dependency in definition.depends_on:
                parent: AssetDefinition | None = (
                    read_asset_definition(dependency) if callable(dependency) else None
                )
                if parent is None:
                    raise ArtifactError(f"Expected a local asset dependency for {name}")
                self.parents[name].append(parent.name)
        if not self.functions:
            raise ArtifactError("No assets found in project.py")
        graph: AssetSelection = AssetSelection(
            definitions=definitions, parents=self.parents
        )
        selected: set[str] = (
            set(definitions) if selection is None else graph.select(selection)
        )
        if not selected:
            raise ArtifactError("Empty asset selection")
        for key in selected:
            if not selected.issuperset(self.parents[key]):
                raise ArtifactError(f"Include upstream dependencies with +{key}")
        self.order: tuple[str, ...] = tuple(
            key
            for key in TopologicalSorter(self.parents).static_order()
            if key in selected
        )
        self.successors = graph.children
        self.requests = plan_resources(
            declarations={key: definitions[key].resources for key in self.order},
            profiles=profiles,
            overrides=overrides,
            select=graph.select,
        )
        return self.requests

    def build(self) -> None:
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
            graph=EngineGraph(frozenset(self.order), self.successors.__getitem__),
            limits=EngineLimits(limit, {"local": 1} if in_process else {}, in_process),
            claims=(None, str),
            failure=ArtifactError,
        )
        self.engine.start(
            waits={key: len(value) for key, value in self.parents.items()},
            pass_through=frozenset(),
        )
        self.engine.seed(self.order)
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
