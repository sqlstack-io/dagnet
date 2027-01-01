"""Explicit interactive approval responses."""

APPROVAL: frozenset[str] = frozenset({"y", "yes"})
EVIDENCE: str = "evidence"
EVIDENCE_CHUNK: int = 64 * 1024
DEBUG: str = "debug"
OUTSIDE_INPUT: str = "outside"
UNKNOWN_UNTIL_RUN: str = "unknown_until_run"
PAUSED: str = "paused"
MAX_SENSOR_RUN_REQUESTS: int = 100
CONTEXT: str = "ctx"
MISSING: str = "missing"
SOURCES: str = "sources"
SECRET_TYPE_MARKER: str = "Secret"
INIT: str = "init"
JANITOR: str = "janitor"
PUBLISH: str = "publish"
LOCATION_WORKER: str = "location-worker"
LOCATION_TOKEN_ENV: str = "DAGNET_LOCATION_TOKEN"
CLONE: str = "clone"
PLAN: str = "plan"
CHECK: str = "check"
DAG: str = "dag"
PACKAGE_INIT: str = "__init__.py"
EXCLUDE_PATTERNS: str = "exclude_patterns"
ENV_FILE: str = "env_file"

UNSTORED_DECLARATION_KEYS: tuple[str, ...] = ("name", "schedule")

CRON_SCHEDULE_KEYS: tuple[str, ...] = ("cron", "timezone")

UPSTREAM_OUTCOMES: str = "upstream_outcomes"
PLACEMENT: str = "placement"

UPSTREAM_VERDICTS: dict[str, str] = {
    "succeeded": "success",
    "failed": "failed",
    "not_run": "hard",
    "kept": "soft",
}
