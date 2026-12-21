from dataclasses import dataclass


@dataclass(frozen=True)
class OverrideCase:
    description: str
    options: tuple[str, ...]
    expected_value: str
