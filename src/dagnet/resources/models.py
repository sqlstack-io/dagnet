"""Capacity requested by assets and reported by hardware probes."""

from collections.abc import Mapping
from dataclasses import dataclass, field
from decimal import Decimal
from types import MappingProxyType
from typing import Annotated, Self

from pydantic import BaseModel, Field, StrictBool, StrictInt, model_validator

from dagnet.python_nodes.constants import GPU
from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError
from dagnet.resources.exceptions import InventoryError
from dagnet.resources.types import ResourceAmount, ResourceName, ResourceSize


@dataclass(frozen=True)
class ResourceLease:
    """One device's contribution to a node, in millionths of a unit and bytes."""

    kind: str
    unit_id: str
    amount_microunits: int
    memory_bytes: int
    attributes: Mapping[str, str]

    def __post_init__(self) -> None:
        object.__setattr__(self, "attributes", MappingProxyType(dict(self.attributes)))


@dataclass(frozen=True)
class BoundEnvironment:
    """Environment variables for just the child that owns the device."""

    env: Mapping[str, str]


@dataclass(frozen=True)
class LeasedResources:
    """Capacity assigned to this node, with both memory amounts in bytes."""

    cpu: int = 0
    memory: int = 0
    gpu: float = 0
    gpu_memory: int = 0
    extra: Mapping[str, float] = field(default_factory=lambda: MappingProxyType({}))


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
        for amount in (self.gpu, *self.extra.values()):
            if amount is None:
                continue
            micros: Decimal = Decimal(str(amount)) * 1_000_000
            if micros != micros.to_integral_value() or micros > 2**63 - 1:
                raise PythonNodeDiscoveryError(
                    f"Device amount {amount} must fit in integer millionths"
                )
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
        if self.gpu and not self.gpu.is_integer() and not self.gpu_memory:
            raise PythonNodeDiscoveryError(
                "A fractional gpu request requires gpu_memory"
            )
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


class ResourceUnit(BaseModel, frozen=True, extra="forbid"):
    unit_id: Annotated[str, Field(min_length=1)]
    kind: ResourceName
    total_capacity: Annotated[Decimal, Field(gt=0, decimal_places=6)] = Decimal(1)
    divisible: StrictBool = False
    attributes: dict[str, str] = {}
    memory_bytes: Annotated[StrictInt, Field(ge=0)] = 0
    live_free_bytes: Annotated[StrictInt, Field(ge=0)] | None = None

    def reading(self, labels: dict[str, str]) -> dict:
        if (
            self.live_free_bytes is not None
            and self.live_free_bytes > self.memory_bytes
        ):
            raise InventoryError(f"Free memory exceeds total memory on {self.unit_id}")
        amount: int = int(self.total_capacity * 1_000_000)
        if amount > 2**63 - 1:
            raise InventoryError(f"Capacity too large on {self.unit_id}")
        return self.model_dump(exclude={"total_capacity"}) | {
            "capacity_microunits": amount,
            "attributes": labels | self.attributes,
        }
