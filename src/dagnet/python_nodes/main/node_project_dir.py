"""Locate the project that owns a Python node."""

from pathlib import Path

from dagnet.python_nodes.constants import PYTHON_NODE_ROOT


def node_project_dir(file_path: Path) -> Path:
    """The project holding node file `file_path`: the folder above its `python/nodes/`, else its own folder."""

    node_root: tuple[str, ...] = Path(PYTHON_NODE_ROOT).parts
    for parent in file_path.parents:
        if parent.parts[-len(node_root) :] == node_root:
            return parent.parents[len(node_root) - 1]
    return file_path.parent
