"""Capacity requested by an asset or profile."""

from typing import Annotated, Self

from pydantic import BaseModel, Field, StrictInt, model_validator

from dagnet.python_nodes.constants import GPU
from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError
from dagnet.resources.types import ResourceAmount, ResourceName, ResourceSize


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
