"""A Python host with two worker slots and a shared orders provider."""

from collections.abc import Callable
from queue import Queue
from threading import Barrier
from typing import ClassVar

from dagnet.engine.classes.dag_engine import DagEngine
from dagnet.engine.models import EngineGraph, EngineLimits, SchedulerState
from dagnet.provider.classes.provider import Provider
from dagnet.provider.classes.session import ProviderSession
from dagnet.provider.main.runtime import invoke_with_providers


class Orders(Provider):
    provider_name: ClassVar[str] = "orders"
    events: list[str] = []

    def setup(self, ctx: object) -> None:
        self.events.append("open")

    def teardown(self) -> None:
        self.events.append("close")


class GraphHost:
    def __init__(self, session: ProviderSession, *, sales: Callable[[], int]) -> None:
        self.session: ProviderSession = session
        self.sales: Callable[[], int] = sales
        self.parents: Barrier = Barrier(2, timeout=5)
        self.states: list[SchedulerState] = []
        self.results: dict[str, int] = {}
        edges: dict[str, list[str]] = {
            "sales": ["summary"],
            "refunds": ["summary"],
            "summary": ["report"],
            "report": [],
        }
        slots: Queue[int] = Queue()
        slots.put(1)
        slots.put(2)
        self.engine: DagEngine[str, int] = DagEngine(
            host=self,
            runners=({"asset": self.run}, lambda key: "asset"),
            slots=slots,
            recovery=self,
            graph=EngineGraph(frozenset({"sales", "refunds", "report"}), edges.__getitem__),
            limits=EngineLimits(2, {}, {}),
            claims=(None, str),
            failure=RuntimeError,
            on_state=self.states.append,
        )
        self.engine.start(waits={"summary": 2, "report": 1}, pass_through=frozenset({"summary"}))
        self.engine.seed(["report", "sales", "refunds"])

    def run(self, *, key: str, slot: int) -> object:
        return invoke_with_providers(
            function={"report": self.report}.get(key, self.asset),
            context=key,
            providers=self.session.providers,
        )

    def asset(self, ctx: str, orders: Orders) -> int:
        orders.events.append(ctx)
        self.parents.wait()
        return {"sales": self.sales, "refunds": lambda: 3}[ctx]()

    def report(self, ctx: str, orders: Orders) -> int:
        orders.events.append(ctx)
        return self.results["sales"] - self.results["refunds"]

    def complete(self, *, key: str, result: int) -> None:
        self.results[key] = result
        self.engine.mark_complete(key)

    def scheduler_failure(
        self, *, step: str, error: Exception, key: str | None = None
    ) -> RuntimeError:
        return RuntimeError(f"{step}: {error}")

    def completion_wait(self, *, in_flight: set[str], polling_claims: bool) -> float:
        return 0.2

    def termination_requested(self) -> bool:
        return False

    def holds(self, key: str) -> bool:
        return False

    def release_claims(self, keys: tuple[str, ...]) -> None:
        pass

    def pre_dispatch(self, key: str) -> bool:
        return True

    def usable(self, connection: int) -> int:
        return connection


def run_step(ctx: str, step: str, orders: Orders) -> str:
    orders.events.append(step)
    return f"{ctx}:{step}"
