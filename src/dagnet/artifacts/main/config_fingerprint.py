"""Identify the configuration, target and locked dependencies once per build."""

import hashlib
import json
from pathlib import Path

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.typed_settings import typed_settings


def config_fingerprint(*, config: dict, target: str, root: Path) -> str:
    try:
        with (root / "uv.lock").open("rb") as lock:
            dependencies: str = hashlib.file_digest(lock, "sha256").hexdigest()
    except FileNotFoundError as error:
        raise ArtifactError(
            f"Missing uv.lock in {root}. Run `uv lock` there. "
            "If there is no pyproject.toml, run `uv init --bare` first."
        ) from error
    content: bytes = json.dumps(
        [typed_settings(config), target, dependencies], sort_keys=True
    ).encode()
    return hashlib.sha256(content).hexdigest()
