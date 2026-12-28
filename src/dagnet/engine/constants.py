"""Dagnet engine constants."""

from __future__ import annotations

import platform
from importlib.metadata import version

RESULT_RUNTIME: tuple[str, str, str] = (platform.python_implementation(), platform.python_version(), version("dagnet"))
CANCEL_GRACE_SECONDS: float = 5.0
WORKER_THREAD_PREFIX: str = "dagnet-build"
ABANDONABLE_THREAD_PREFIX: str = "dagnet-item"
CHECK_FAILURE: str = "fail"
CHECK_STATUSES: dict[str, str] = {"pass": "success", CHECK_FAILURE: "failed", "warn": "warn", "skipped": "skipped"}
UNKNOWN_TARGET_CODE: int = 11

FAILED_VERDICT: str = "failed"
