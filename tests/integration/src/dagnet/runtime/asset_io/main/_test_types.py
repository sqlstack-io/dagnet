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
