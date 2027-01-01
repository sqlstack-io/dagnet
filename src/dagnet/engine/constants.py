"""Dagnet engine constants."""

from __future__ import annotations

CANCEL_GRACE_SECONDS: float = 5.0
VERSION_FIELDS: frozenset[str] = frozenset(("run_id", "ts"))
VERSION_READ: str = "version"
HISTORY_READ: str = "history"
PAYLOAD_READ: str = "payload"
WORKER_THREAD_PREFIX: str = "dagnet-build"
ABANDONABLE_THREAD_PREFIX: str = "dagnet-item"
CHECK_FAILURE: str = "fail"
CHECK_STATUSES: dict[str, str] = {"pass": "success", CHECK_FAILURE: "failed", "warn": "warn", "skipped": "skipped"}
UNKNOWN_TARGET_CODE: int = 11

FAILED_VERDICT: str = "failed"
