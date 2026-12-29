from dataclasses import dataclass


@dataclass(frozen=True)
class ProbePathTestCase:
    description: str
    path: str
    expected_message: str


@dataclass(frozen=True)
class DeviceMaskTestCase:
    description: str
    mask: str
    expected_devices: list[str]


@dataclass(frozen=True)
class SharingTestCase:
    description: str
    sharing: str
    connected: set[str]
    expected_shared: list[str]


@dataclass(frozen=True)
class BindingTestCase:
    description: str
    second_kind: str
    expected_message: str
    expected_cleanup: str


@dataclass(frozen=True)
class NodeLimitTestCase:
    description: str
    cpu: int
    memory: int
    expected_threads: bytes = b""
    expected_bytes: int = 0
    expected_alive: bool = False
