"""Artifact storage protocol."""

KEEP: str = "keep"
TRANSIENT: str = "transient"
ARTIFACTS: str = "artifacts"
DEFAULT_SNAPSHOT: str = "default"
SNAPSHOT_KEY: str = "snapshot"
UUID_VERSION: int = 7
CHUNK_SIZE: int = 8 * 1024 * 1024
RESERVED: frozenset[str] = frozenset(
    {
        "_manifest.json",
        "_VERSION.json",
        "_ARCHIVED.json",
        "_PINNED.json",
        "_CLEANING.json",
    }
)
