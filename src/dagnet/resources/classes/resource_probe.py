"""Discover the units of one custom resource on this worker."""

from abc import ABC, abstractmethod

from dagnet.provider.classes.provider import Provider
from dagnet.resources.models import ResourceUnit


class ResourceProbe(Provider, ABC):
    @abstractmethod
    def probe(self) -> list[ResourceUnit]: ...
