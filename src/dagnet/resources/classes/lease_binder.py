"""Apply custom device grants only for the lifetime of one task process."""

from abc import ABC, abstractmethod
from contextlib import AbstractContextManager

from dagnet.provider.classes.provider import Provider
from dagnet.resources.models import GrantedLease


class LeaseBinder(Provider, ABC):
    @abstractmethod
    def bind(
        self, grants: tuple[GrantedLease, ...]
    ) -> AbstractContextManager[dict[str, str]]: ...
