"""Test-case models for Python node authoring."""

from dataclasses import dataclass
from enum import StrEnum

from dagnet.python_nodes.models import DiscoverDefinition, Item, RetryPolicy


class HostKind(StrEnum):
    DOCUMENT = "document"


@dataclass(frozen=True)
class RetryDelayTestCase:
    description: str
    policy: RetryPolicy
    retry_index: int
    expected_delay: float
    expected_type: type


@dataclass(frozen=True)
class JitteredRetryDelayTestCase:
    description: str
    policy: RetryPolicy
    retry_index: int
    seed: int
    expected_upper_bound: float


@dataclass(frozen=True)
class DiscoveredResultTestCase:
    description: str
    items: tuple[Item, ...]
    expected_items: list[dict[str, object]]


@dataclass(frozen=True)
class DiscoveredArgsErrorTestCase:
    description: str
    args: dict[str, object]
    expected_error_fragment: str


@dataclass(frozen=True)
class DiscoverAuthoringErrorTestCase:
    description: str
    expected_error_fragment: str


@dataclass(frozen=True)
class DiscoverDefinitionTestCase:
    description: str
    expected_definition: DiscoverDefinition
    expected_for_each: str


@dataclass(frozen=True)
class SharedSourceCase:
    description: str
    source: str
    expected_paths: list[str]


@dataclass(frozen=True)
class UnreadableSourceCase:
    description: str
    name: str
    source: str
    expected_error: str
