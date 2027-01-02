from collections.abc import Callable
from dataclasses import dataclass

API_KEY_ENV: str = "DAGNET_API_KEY"


@dataclass(frozen=True)
class CodecCase:
    description: str
    make: Callable
    expected_equal: Callable


@dataclass(frozen=True)
class PayloadCase:
    description: str
    expected_size: int


@dataclass(frozen=True)
class RuntimeItemsCase:
    description: str
    keys: tuple[str, ...]
    expected_values: list[int]


@dataclass(frozen=True)
class RunReadCase:
    description: str
    arguments: tuple[str, ...]
    page: dict
    expected_targets: tuple[str, ...] = ("dev", "test", "orders")


@dataclass(frozen=True)
class InvalidCase:
    description: str
    item: str
    expected_error: str


@dataclass(frozen=True)
class CheckCase:
    description: str
    item: str
    expected_status: str
    severity: str = "error"


@dataclass(frozen=True)
class DownstreamCase:
    description: str
    expected_first_error: str
    expected_summary: int
    expected_orders_runs: int


@dataclass(frozen=True)
class GroupUpstreamCase:
    description: str
    upstream_outcomes: list[dict[str, str]]
    expected_outcomes: dict[str, str]


@dataclass(frozen=True)
class ReachedEditCase:
    description: str
    edited: str
    old: str
    new: str
    expected_line: bytes
