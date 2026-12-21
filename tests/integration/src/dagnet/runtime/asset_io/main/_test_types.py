from collections.abc import Callable
from dataclasses import dataclass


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
class InvalidCase:
    description: str
    item: str
    expected_error: str


@dataclass(frozen=True)
class SelectionCase:
    description: str
    args: tuple[str, ...]
    expected_values: tuple[str, ...]
    expected_quantity: int = 1
