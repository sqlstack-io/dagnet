from contextlib import AbstractContextManager
from dataclasses import dataclass

API_KEY_ENV: str = "DAGNET_API_KEY"


@dataclass(frozen=True)
class CheckoutCase:
    description: str
    branch: str | None
    typed: str | None
    expected_value: str


@dataclass(frozen=True)
class PublisherCase:
    description: str
    credential: str | None
    expected_key: str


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


@dataclass(frozen=True)
class BundleCase:
    description: str
    value: str
    expected_error: str


@dataclass(frozen=True)
class GenerationCase:
    description: str
    typed: str
    expected_roles: dict | None


@dataclass(frozen=True)
class SandboxWorkerCase:
    description: str
    order_count: int
    expected_status: str
    wait_for: str
    expected_observation: str | int
    existing_files: tuple[str, ...] = ()
    expected_incomplete: bool = False
    expected_streams: tuple[tuple[str], ...] = (("stdout",),)


@dataclass(frozen=True)
class DevelopmentCase:
    description: str
    options: tuple[str, ...]
    expected_status: tuple[str] | None


@dataclass(frozen=True)
class PollCase:
    description: str
    key: str
    expected_error: str


@dataclass(frozen=True)
class DeliveryCase:
    description: str
    kind: str
    expected_status: str
    count: str
    failed_checks: tuple[str, ...]


@dataclass(frozen=True)
class SourcesCase:
    description: str
    files: int
    assets_per_file: int
    expected_last_lines: dict
    #: How the files end their lines; the text sent always ends them with `\n`.
    newline: str = "\n"


@dataclass(frozen=True)
class DeclarationsCase:
    description: str
    sensor_preamble: str
    expected_sensor_line: int


@dataclass(frozen=True)
class IdentityCase:
    description: str
    edited: str
    old: str
    new: str
    expected_changed: dict[str, bool]
