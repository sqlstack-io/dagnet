"""Identify the configuration, target and locked dependencies once per build."""

import hashlib
import json
from pathlib import Path


def config_fingerprint(*, config: dict, target: str, root: Path) -> str:
    try:
        with (root / "uv.lock").open("rb") as lock:
            dependencies: str | None = hashlib.file_digest(lock, "sha256").hexdigest()
    except FileNotFoundError:
        dependencies = None
    content: bytes = json.dumps(
        [config, target, dependencies], sort_keys=True, default=str
    ).encode()
    return hashlib.sha256(content).hexdigest()
