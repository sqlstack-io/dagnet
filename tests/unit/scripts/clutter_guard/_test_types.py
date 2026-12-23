from dataclasses import dataclass


@dataclass(frozen=True)
class TextFindingsTestCase:
    description: str
    text: str
    error_codes: frozenset[str]
    expected_classes: list[str]


@dataclass(frozen=True)
class DeclaredCodesTestCase:
    description: str
    text: str
    expected_codes: frozenset[str]


@dataclass(frozen=True)
class PathFindingsTestCase:
    description: str
    path: str
    expected_classes: list[str]


@dataclass(frozen=True)
class GuardRunTestCase:
    description: str
    files: dict[str, str]
    expected_exit: int
