"""Dagnet engine constants."""

from __future__ import annotations

CANCEL_GRACE_SECONDS: float = 5.0
WORKER_THREAD_PREFIX: str = "dagnet-build"
ABANDONABLE_THREAD_PREFIX: str = "dagnet-item"
CHECK_FAILURE: str = "fail"
# A check's status as the worker report words a node's.
CHECK_STATUSES: dict[str, str] = {"pass": "success", CHECK_FAILURE: "failed", "warn": "warn", "skipped": "skipped"}
UNKNOWN_TARGET_CODE: int = 11

FAILED_VERDICT: str = "failed"
