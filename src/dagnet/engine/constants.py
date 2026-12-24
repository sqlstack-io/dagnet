"""Dagnet engine constants."""

from __future__ import annotations

CANCEL_GRACE_SECONDS: float = 5.0
WORKER_THREAD_PREFIX: str = "dagnet-build"
ABANDONABLE_THREAD_PREFIX: str = "dagnet-item"
CHECK_FAILURE: str = "fail"
UNKNOWN_TARGET_CODE: int = 11

FAILED_VERDICT: str = "failed"
