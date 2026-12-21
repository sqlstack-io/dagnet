"""States eligible for artifact cleanup."""

TERMINAL_FAILURES: frozenset[str] = frozenset({"FAILED", "CANCELLED", "LOST"})
UPLOADING: str = "uploading"
