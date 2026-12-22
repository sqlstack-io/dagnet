"""Bind immutable versions to graph nodes before requesting worker execution."""

from collections.abc import Callable, Iterable
from copy import deepcopy
from queue import Queue
from uuid import UUID

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.models import ArtifactVersion
from dagnet.engine.classes.asset_plan import AssetPlan
from dagnet.engine.classes.dag_engine import DagEngine
from dagnet.engine.main._prepare_asset import prepare_asset
from dagnet.engine.models import EngineGraph, EngineLimits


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
        self.pending: dict[str, Callable[[], ArtifactVersion]] = {}
        self.results: dict[str, ArtifactVersion] = {}

    def build(self, plan: AssetPlan) -> None:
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

    def pre_dispatch(self, key: str) -> bool:
        task: ArtifactVersion | Callable[[], ArtifactVersion] = prepare_asset(
            store=self.store,
            function=self.plan.functions[key],
            run_id=self.run_id,
            inputs={name: self.results[name] for name in self.plan.parents[key]},
            vars=deepcopy(self.vars),
            config_fingerprint=self.config_fingerprint,
            reuse=self.reuse,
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
