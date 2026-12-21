from contextlib import AbstractContextManager
from dataclasses import dataclass


@dataclass(frozen=True)
class CheckoutCase:
    description: str
    branch: str | None
    typed: str | None
    expected_value: str


@dataclass(frozen=True)
class PublicationCase:
    description: str
    status: dict | None
    expected_result: AbstractContextManager


@dataclass(frozen=True)
class IgnoreCase:
    description: str
    pattern: str
    expected_files: list[str]
