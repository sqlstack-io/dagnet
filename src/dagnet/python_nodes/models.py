"""Public Python-node authoring models."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from dataclasses import dataclass, field
from enum import StrEnum
from typing import Annotated, Self

from pydantic import BaseModel, Field, StrictInt, model_validator

from dagnet._native import retry_policy_exceptions
from dagnet.python_nodes.constants import GPU
from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError
from dagnet.python_nodes.types import NodeSetKind, PythonCheckSeverity
from dagnet.resources.types import ResourceAmount, ResourceName, ResourceSize


@dataclass(frozen=True)
class SourceColumnEntry:
    name: str
    type: str | None = None
    nullable: bool | None = None
    description: str | None = None
    meta: dict[str, object] = field(default_factory=dict)


@dataclass(frozen=True)
class ResourceRef:
    """A named dependency supplied by a host."""

    kind: StrEnum
    name: str


@dataclass(frozen=True)
class NodeSetRef:
    """A dependency on a job's or tag's end nodes, resolved into node edges at compile."""

    kind: NodeSetKind
    name: str
    exclude: str | None = None

    def __str__(self) -> str:
        """Render as the authoring call."""

        exclude: str = "" if self.exclude is None else f', exclude="{self.exclude}"'
        return f'{self.kind.value}("{self.name}"{exclude})'


@dataclass(frozen=True)
class ColumnLineageRef:
    """Graph-based upstream column reference for declared Python-node lineage."""

    node: str
    column: str


@dataclass(frozen=True, init=False)
class RetryPolicy:
    """Retry policy metadata for Python-node execution."""

    max_attempts: int
    retry_on: tuple[type[BaseException], ...]
    initial_delay_seconds: float
    backoff_multiplier: float
    max_delay_seconds: float | None
    max_elapsed_seconds: float | None
    jitter: bool

    def __init__(
        self,
        *,
        max_attempts: int = 3,
        retry_on: type[BaseException]
        | tuple[type[BaseException], ...]
        | list[type[BaseException]] = Exception,
        initial_delay_seconds: float = 1.0,
        backoff_multiplier: float = 2.0,
        max_delay_seconds: float | None = 30.0,
        max_elapsed_seconds: float | None = None,
        jitter: bool = True,
    ) -> None:
        normalized_retry_on: tuple[type[BaseException], ...] = retry_policy_exceptions(
            max_attempts=max_attempts,
            retry_on=retry_on,
            initial_delay_seconds=initial_delay_seconds,
            backoff_multiplier=backoff_multiplier,
            max_delay_seconds=max_delay_seconds,
            max_elapsed_seconds=max_elapsed_seconds,
        )
        object.__setattr__(self, "max_attempts", max_attempts)
        object.__setattr__(self, "retry_on", normalized_retry_on)
        object.__setattr__(self, "initial_delay_seconds", initial_delay_seconds)
        object.__setattr__(self, "backoff_multiplier", backoff_multiplier)
        object.__setattr__(self, "max_delay_seconds", max_delay_seconds)
        object.__setattr__(self, "max_elapsed_seconds", max_elapsed_seconds)
        object.__setattr__(self, "jitter", jitter)


@dataclass(frozen=True)
class FactoryDefinition:
    """Metadata attached to a Python-node factory function."""

    name: str


@dataclass(frozen=True)
class DiscoverDefinition:
    """Metadata attached to a function that discovers a set of items at publish."""

    name: str
    check_every: str | None = None
    targets: tuple[str, ...] = ()


@dataclass(frozen=True)
class Item:
    """One discovered item: its ID, the items or nodes it waits on, and its nodes' arguments."""

    id: str
    depends_on: tuple[str | ResourceRef | NodeSetRef, ...] = ()
    args: Mapping[str, object] = field(default_factory=dict)


@dataclass(frozen=True)
class Discovered:
    """What a discover function returns: its items, and optional set-wide tags and parallelism."""

    items: tuple[Item, ...]
    tags: Mapping[str, object] | None = None
    max_parallel: int | None = None


@dataclass(frozen=True)
class DiscoveredItemRef:
    """A discovered item's dependency on another item of its set, by node name."""

    name: str


class Resources(BaseModel, frozen=True, extra="forbid"):
    """The capacity one asset requests for its step."""

    cpu: Annotated[StrictInt, Field(gt=0)] | None = None
    memory: ResourceSize | None = None
    gpu: ResourceAmount | None = None
    gpu_memory: ResourceSize | None = None
    selector: dict[str, list[str]] = {}
    extra: dict[ResourceName, ResourceAmount] = {}

    @model_validator(mode="after")
    def checked_request(self) -> Self:
        if not (self.cpu or self.memory or self.gpu or self.extra):
            raise PythonNodeDiscoveryError(
                "Request CPU, memory, GPU or a custom device"
            )
        if self.extra.keys() & {"cpu", "memory", "gpu", "gpu_memory"}:
            raise PythonNodeDiscoveryError(
                "Use the named CPU, memory and GPU fields instead of extra"
            )
        if self.gpu_memory and not self.gpu:
            raise PythonNodeDiscoveryError("gpu_memory requires gpu")
        for key, values in self.selector.items():
            kind, _, attribute = key.partition(".")
            if (
                not attribute.strip()
                or not values
                or not all(v.strip() for v in values)
            ):
                raise PythonNodeDiscoveryError(
                    f"Expected a device attribute and values for {key!r}"
                )
            if not (kind == GPU and self.gpu) and kind not in self.extra:
                raise PythonNodeDiscoveryError(
                    f"Selector {key!r} requires an amount for {kind}"
                )
        return self


@dataclass(frozen=True)
class AssetDefinition:
    """Metadata attached to a decorated Dagnet asset function."""

    name: str
    depends_on: tuple[Callable[..., object] | ResourceRef | NodeSetRef, ...] = ()
    tags: tuple[str, ...] = ()
    group: str | None = None
    description: str | None = None
    meta: dict[str, object] | None = None
    columns: tuple[SourceColumnEntry, ...] = ()
    column_lineage: dict[str, tuple[ColumnLineageRef, ...]] | None = None
    retry: RetryPolicy | None = None
    for_each: str | None = None
    targets: tuple[str, ...] = ()
    cancel_grace: str | None = None
    cancel_grace_seconds: int | None = None
    retention: str = "keep"
    cache: bool = False
    resources: Resources | str | None = None


@dataclass(frozen=True)
class CheckDefinition:
    """Metadata attached to a decorated Dagnet check function."""

    name: str
    depends_on: tuple[Callable[..., object] | ResourceRef | NodeSetRef, ...]
    severity: PythonCheckSeverity = PythonCheckSeverity.ERROR
    tags: tuple[str, ...] = ()
    group: str | None = None
    description: str | None = None
    meta: dict[str, object] | None = None
    targets: tuple[str, ...] = ()
    cancel_grace: str | None = None
    cancel_grace_seconds: int | None = None


@dataclass(frozen=True)
class PythonIdentityDependency:
    """One first-party module a Python node reaches through its calls and imports, whole."""

    kind: str
    module: str
    qualname: str
    source_path: str
    source_hash: str
    source_text: str


@dataclass(frozen=True)
class PythonNodeIdentity:
    """What a Python node's code is: its own source and config, and every first-party module it reaches."""

    node_type: str
    node_name: str
    source_path: str
    source_hash: str
    definition_hash: str
    version_hash: str
    dependencies: tuple[PythonIdentityDependency, ...]
    definition_json: str
    metadata_json: str
