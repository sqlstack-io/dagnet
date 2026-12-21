"""A Python host with bounded worker slots and a shared orders provider."""

import time
from collections.abc import Callable
from queue import Empty, Queue
from threading import Barrier, Condition, Event
from typing import ClassVar

from dagnet.engine.classes.dag_engine import DagEngine
from dagnet.engine.models import EngineGraph, EngineLimits, NodeCompletion, SchedulerState
from dagnet.provider.classes.provider import Provider
from dagnet.provider.classes.session import ProviderSession
from dagnet.provider.main.runtime import invoke_with_providers
from dagnet.runtime.execution_limits.exceptions import ExecutionDurationLimitError
from dagnet.runtime.execution_limits.main.execution_deadline_scope import execution_deadline_scope


class Orders(Provider):
    provider_name: ClassVar[str] = "orders"
    events: list[str] = []

    def setup(self, ctx: object) -> None:
        self.events.append("open")

    def teardown(self) -> None:
        self.events.append("close")


class Peak:
    def __init__(self, limit: int) -> None:
        self.lock = Condition()
        self.limit = limit
        self.active = self.maximum = self.calls = 0

    def work(self) -> None:
        with self.lock:
            self.calls += 1
            self.active += 1
            self.maximum = max(self.maximum, self.active)
            self.lock.notify_all()
            assert self.lock.wait_for(lambda: self.maximum >= self.limit, timeout=5)
        try:
            time.sleep(0.03)
        finally:
            with self.lock:
                self.active -= 1


class GraphHost:
    def __init__(
        self,
        session: ProviderSession,
        *,
        sales: Callable[[], int],
        limit: int = 2,
        roots: tuple[str, ...] = ("sales", "refunds"),
    ) -> None:
        self.session: ProviderSession = session
        self.sales: Callable[[], int] = sales
        self.parents: Barrier = Barrier(min(limit, len(roots)), timeout=5)
        self.checked: list[int] = []
        self.states: list[SchedulerState] = []
        self.results: dict[str, int] = {}
        edges: dict[str, list[str]] = {
            **dict.fromkeys(roots, ["summary"]),
            "summary": ["report"],
            "report": [],
        }
        slots: Queue[int] = Queue()
        for slot in range(1, limit + 1):
            slots.put(slot)
        self.engine: DagEngine[str, int] = DagEngine(
            host=self,
            runners=({"asset": self.run}, lambda key: "asset"),
            slots=slots,
            recovery=self,
            graph=EngineGraph(frozenset((*roots, "report")), edges.__getitem__),
            limits=EngineLimits(limit, {}, {}),
            claims=(None, str),
            failure=RuntimeError,
            abandonable=True,
            on_state=self.states.append,
        )
        self.engine.start(
            waits={"summary": len(roots), "report": 1}, pass_through=frozenset({"summary"})
        )
        self.engine.seed(["report", *roots])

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

    def settle_after_cancel(
        self,
        *,
        completions: Queue[NodeCompletion[str, int]],
        in_flight: set[str],
        finish: Callable[[str], None],
    ) -> bool:
        try:
            while in_flight:
                finish(completions.get(timeout=0.5).key)
        except Empty:
            self.session.leave_open()
            return True
        return False

    def check_before_reuse(self, connection: int) -> None:
        self.checked.append(connection)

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


def stuck_build(limit: int) -> None:
    release: Event = Event()
    entered: Event = Event()
    orders: Orders = Orders()

    def stuck() -> int:
        entered.set()
        release.wait(timeout=45)
        return 12

    try:
        with (
            ProviderSession({"orders": orders}) as session,
            execution_deadline_scope(
                max_duration_seconds=1, max_duration="1s", target_name="orders", remediation=None
            ),
        ):
            host: GraphHost = GraphHost(
                session, sales=stuck, limit=limit, roots=("refunds", "sales")
            )
            host.engine.run_concurrent()
    except ExecutionDurationLimitError as error:
        assert entered.is_set()
        assert host.results == {"refunds": 3}
        assert host.engine.in_flight == {"sales"}
        assert host.engine.slots.qsize() == limit - 1
        assert "report" not in orders.events
        assert "close" not in orders.events
        raise SystemExit(
            f"{error.code}: {error}\nStopped waiting for {', '.join(host.engine.in_flight)}"
        ) from error
    finally:
        release.set()
