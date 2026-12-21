"""Plan partial overrides separately from complete asset declarations."""

from dataclasses import dataclass, field
from pathlib import Path
from typing import Annotated, Literal, Self
from uuid import UUID

from pydantic import BaseModel, Field, StrictInt, model_validator

from dagnet.artifacts.models import ArtifactVersion
from dagnet.resources.constants import (
    AUTO,
    CPU,
    GPU,
    GPU_MEMORY,
    LOCAL,
    MEMORY,
    SIZE_UNITS,
    WHOLE,
)
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.types import Amount, Name, Size
from dagnet.snapshots.models import Bundle


class NvidiaSettings(BaseModel, frozen=True, extra="forbid"):
    sharing: Literal["exclusive", "mps"] = "exclusive"
    max_shares_per_gpu: Annotated[StrictInt, Field(ge=2, le=100)] = 4


class WorkerResources(BaseModel, frozen=True, extra="forbid"):
    paths: list[Path] = []
    probes: list[Name] = [AUTO]
    binders: list[Name] = [AUTO]
    nvidia: NvidiaSettings = NvidiaSettings()
    labels: dict[str, str] = {}


class ResourceUnit(BaseModel, frozen=True, extra="forbid"):
    unit_id: Annotated[str, Field(min_length=1)]
    kind: Name
    total_capacity: Amount = 1
    divisible: bool = False
    attributes: dict[str, str] = {}
    memory_bytes: Annotated[StrictInt, Field(ge=0)] = 0
    live_free_bytes: Annotated[StrictInt, Field(ge=0)] | None = None

    def wire(self) -> dict:
        micros: int = round(self.total_capacity * WHOLE)
        if not micros or micros / WHOLE != self.total_capacity:
            raise ResourceError(f"Invalid capacity for {self.unit_id}")
        return self.model_dump(exclude={"total_capacity"}) | {"capacity_micros": micros}


@dataclass(frozen=True)
class GrantedLease:
    unit_id: str
    amount: float
    memory_bytes: int


class Resources(BaseModel, frozen=True, extra="forbid"):
    cpu: Annotated[StrictInt, Field(gt=0)] | None = None
    memory: Size | None = None
    gpu: Amount | None = None
    gpu_memory: Size | None = None
    selector: dict[str, list[str]] = {}
    extra: dict[Name, Amount] = {}

    @model_validator(mode="after")
    def checked_request(self) -> Self:
        if not self.model_dump(exclude_none=True, exclude_defaults=True):
            raise ResourceError(
                "A resource request needs at least one amount or selector"
            )
        if self.extra.keys() & {CPU, GPU, MEMORY, GPU_MEMORY}:
            raise ResourceError(
                "Use the named CPU, memory and GPU fields instead of extra"
            )
        for name, values in self.selector.items():
            kind, separator, attribute = name.partition(".")
            if (
                not separator
                or not kind
                or not attribute
                or not values
                or not all(values)
            ):
                raise ResourceError(
                    f"Expected a device attribute and values for {name!r}"
                )
        return self

    def memory_bytes(self) -> int:
        if self.memory is None:
            return 0
        return int(self.memory[:-2]) * SIZE_UNITS[self.memory[-2:]]

    def devices(self) -> set[str]:
        kinds: set[str] = set(self.extra)
        if self.gpu is not None:
            kinds.add(GPU)
        return kinds

    def required_devices(self) -> set[str]:
        kinds: set[str] = self.devices()
        if self.gpu_memory is not None:
            kinds.add(GPU)
        kinds.update(key.partition(".")[0] for key in self.selector)
        kinds.discard(CPU)
        return kinds


@dataclass(frozen=True)
class ResourcePlan:
    before: Resources | None
    after: Resources | None
    applied: list[str] = field(default_factory=list)
    skipped: dict[str, str] = field(default_factory=dict)


@dataclass(frozen=True)
class Invocation:
    inputs: dict[str, ArtifactVersion]
    version: ArtifactVersion
    parameters: dict[str, object]
    resources: Resources


@dataclass(frozen=True)
class PublishedInvocation(Invocation):
    bundle: Bundle
    location: UUID
    snapshot: UUID


@dataclass(frozen=True)
class AssetTask(Invocation):
    project: Path
    uri: str
    database: Path
    cache: Path
    key: str | None


class WorkerSettings(BaseModel, frozen=True, extra="forbid"):
    server: str
    pool: Name
    identity: UUID
    env_mode: Literal["uv", "local"] = "uv"
    image_bundle: Bundle | None = None
    token_env: Name = "DGN_WORKER_TOKEN"
    idle_shutdown: str = "0s"
    launcher: Literal["subprocess"] = "subprocess"

    @model_validator(mode="after")
    def checked_image(self) -> Self:
        if (self.env_mode == LOCAL) != (self.image_bundle is not None):
            raise ResourceError("Set image_bundle exactly when env_mode is local")
        return self
