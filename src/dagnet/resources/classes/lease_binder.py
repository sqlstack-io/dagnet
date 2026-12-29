"""Operator hooks for one device held by a node."""

from abc import ABC, abstractmethod
from typing import ClassVar

from dagnet.resources.models import BoundEnvironment, ResourceLease


class LeaseBinder(ABC):
    kind: ClassVar[str]

    @abstractmethod
    def bind(self, lease: ResourceLease) -> BoundEnvironment: ...

    @abstractmethod
    def cleanup(self, lease: ResourceLease) -> None: ...
