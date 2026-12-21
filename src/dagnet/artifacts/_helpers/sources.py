"""Enumerate regular files without following links outside a checkpoint."""

from pathlib import Path

from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.component import component


def sources(path: Path) -> dict[str, Path]:
    if path.is_symlink() or not (path.is_file() or path.is_dir()):
        raise ArtifactError(f"Expected a regular file or directory: {path}")
    files: dict[str, Path] = {}
    root: Path = path if path.is_dir() else path.parent
    for source in sorted(path.rglob("*")) if path.is_dir() else [path]:
        if source.is_symlink():
            raise ArtifactError(f"Artifact contains a symbolic link: {source}")
        if source.is_dir():
            continue
        if not source.is_file():
            raise ArtifactError(f"Not a regular file: {source}")
        files["/".join(component(part) for part in source.relative_to(root).parts)] = (
            source
        )
    return files
