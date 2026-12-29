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
