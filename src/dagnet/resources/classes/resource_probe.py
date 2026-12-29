"""An execution host's reading of one kind of hardware."""

from abc import ABC, abstractmethod
from typing import ClassVar

from dagnet.resources.models import ResourceUnit


class ResourceProbe(ABC):
    kind: ClassVar[str]

    @abstractmethod
    def probe(self) -> list[ResourceUnit]: ...
