"""Provider definitions passed to a runtime session."""

from dataclasses import dataclass

from dagnet.provider.classes.provider import Provider


@dataclass(frozen=True)
class DiscoveredProvider:
    name: str
    provider_class: type[Provider]
