from dataclasses import dataclass
from typing import NamedTuple


@dataclass(frozen=True)
class BuildCase:
    description: str
    change: tuple[str, str]
    expected_message: str
    expected_exit: int = 1
    expected_output: str = ""


@dataclass(frozen=True)
class RunCase:
    description: str
    expected_keys: tuple[str, ...]


@dataclass(frozen=True)
class MessageCase:
    description: str
    expected_message: str


@dataclass(frozen=True)
class LimitCase:
    description: str
    expected_peak: int


@dataclass(frozen=True)
class TimeoutCase:
    description: str
    limit: int
    expected_code: str


class Item(NamedTuple):
    index: int
    failure: Exception | None = None
