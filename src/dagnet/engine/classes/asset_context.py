"""Scratch space scoped to one worker attempt."""

from pathlib import Path

from dagnet.artifacts.main.component import component
from dagnet.resources.models import Resources


class AssetContext:
    def __init__(
        self, root: Path, *, params: dict[str, object], resources: Resources | None
    ) -> None:
        self._root = root
        self.params = params
        self._resources = resources

    @property
    def resources(self) -> Resources | None:
        return self._resources

    def scratch_dir(self, name: str) -> Path:
        directory: Path = self._root / component(name)
        directory.mkdir(exist_ok=True)
        return directory
