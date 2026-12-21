from dataclasses import dataclass


@dataclass(frozen=True)
class CheckoutCase:
    description: str
    branch: str | None
    typed: str | None
    expected_value: str


@dataclass(frozen=True)
class BundleCase:
    description: str
    value: str
    expected_error: str
