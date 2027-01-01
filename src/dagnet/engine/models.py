"""Dagnet engine shapes: a node's completion and the dispatch frontier it reports."""

from __future__ import annotations

from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass, field
from datetime import datetime

from dagnet.engine.classes.observed_result import ObservedResult
from dagnet.python_nodes.types import PythonCheckSeverity, SkipMode


@dataclass(frozen=True)
class NodeCompletion[KeyT, ResultT]:
    """A node's result or escaped error from a worker; with `partial`, a node another ended."""

    key: KeyT
    result: ResultT | None = None
    error: BaseException | None = None
    partial: bool = False


@dataclass(frozen=True)
class SchedulerState:
    """Observable concurrent scheduler frontier state."""

    running: int
    ready: int
    waiting: int
    limit: int
    aborted: int = 0


@dataclass(frozen=True)
class EngineGraph[KeyT]:
    """The nodes a run settles and, for each, the nodes that wait for it."""

    selected: frozenset[KeyT]
    successors: Callable[[KeyT], Iterable[KeyT]]


@dataclass(frozen=True)
class EngineLimits[KeyT]:
    """How many nodes run at once, overall and in each job a node takes a place in."""

    max_concurrency: int
    job_limits: Mapping[str, int]
    node_jobs: Mapping[KeyT, tuple[str, ...]]


@dataclass(frozen=True, slots=True)
class NodeResultEnvelope(ObservedResult):
    """User-facing persisted runtime result envelope."""

    node_type: str
    node_name: str
    run_id: str
    status: str
    payload: object | None
    metadata: dict[str, object]
    error_message: str | None
    materialized: bool | None
    ts: datetime


@dataclass(frozen=True)
class PythonNodeSkipResult:
    """User-facing skip signal returned by a Python node."""

    reason: str
    mode: SkipMode = SkipMode.SOFT
    metadata: dict[str, object] = field(default_factory=dict)


@dataclass(frozen=True)
class PythonCheckResult:
    """User-facing result returned by a Python check node."""

    passed: bool
    message: str | None = None
    metadata: dict[str, object] = field(default_factory=dict)
    severity: PythonCheckSeverity | None = None


@dataclass(frozen=True)
class PythonNodeResult:
    """User-facing successful result returned by a Python node."""

    payload: object | None = None
    metadata: dict[str, object] = field(default_factory=dict)
    materialized: bool | None = None
