"""Scratch space scoped to one worker attempt."""

from pathlib import Path

from dagnet.artifacts.main.component import component


class AssetContext:
    def __init__(self, root: Path, *, params: dict[str, object]) -> None:
        self._root = root
        self.params = params

    def scratch_dir(self, name: str) -> Path:
        directory: Path = self._root / component(name)
        directory.mkdir(exist_ok=True)
        return directory
