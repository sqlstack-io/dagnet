"""Locate the project that owns a Python node."""

from pathlib import Path

from dagnet.python_nodes.constants import PYTHON_NODE_ROOT, PYTHON_PROVIDER_ROOT


def node_project_dir(file_path: Path) -> Path:
    """The project above python/nodes or python/providers, else the file's folder."""

    roots: tuple[tuple[str, ...], ...] = (Path(PYTHON_NODE_ROOT).parts, Path(PYTHON_PROVIDER_ROOT).parts)
    for parent in file_path.parents:
        if parent.parts[-2:] in roots:
            return parent.parent.parent
    return file_path.parent
