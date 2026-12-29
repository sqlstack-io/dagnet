"""Ask the CUDA driver which visible devices actually use the operator's MPS service."""

import ctypes
import subprocess
import sys
from uuid import UUID

import psutil


def shared_devices() -> set[str]:
    """CU_DEVICE_ATTRIBUTE_MPS_ENABLED (133) describes contexts created by this client."""
    driver: ctypes.CDLL = ctypes.CDLL("libcuda.so.1")
    count: ctypes.c_int = ctypes.c_int()
    if driver.cuInit(0) or driver.cuDeviceGetCount(ctypes.byref(count)):
        return set()
    devices: set[str] = set()
    for ordinal in range(count.value):
        device: ctypes.c_int = ctypes.c_int()
        enabled: ctypes.c_int = ctypes.c_int()
        raw: ctypes.Array = ctypes.create_string_buffer(16)
        if (
            driver.cuDeviceGet(ctypes.byref(device), ordinal) == 0
            and driver.cuDeviceGetAttribute(ctypes.byref(enabled), 133, device) == 0
            and enabled.value == 1
            and driver.cuDeviceGetUuid(raw, device) == 0
        ):
            devices.add(f"GPU-{UUID(bytes=raw.raw)}")
    return devices


def probe() -> set[str]:
    """Use a fresh process to observe daemon restarts despite CUDA's initialization cache."""
    if not psutil.LINUX:
        return set()
    try:
        result: subprocess.CompletedProcess[str] = subprocess.run(
            [sys.executable, "-I", "-B", __file__],
            capture_output=True,
            text=True,
            timeout=5,
        )
    except (OSError, subprocess.TimeoutExpired):
        return set()
    return set(result.stdout.splitlines()) if result.returncode == 0 else set()


if __name__ == "__main__":
    print(*shared_devices(), sep="\n")
