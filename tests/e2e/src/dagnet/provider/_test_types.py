from dataclasses import dataclass


@dataclass(frozen=True)
class HookCase:
    description: str
    expected_events: tuple[str, ...]


@dataclass(frozen=True)
class InjectionCase:
    description: str
    parameter: str
    expected_value: str
