"""A directory whose files can be fetched independently."""

from __future__ import annotations

import shutil
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import BinaryIO

from dagnet.artifacts._helpers.sources import sources
from dagnet.artifacts.classes.artifact_file import ArtifactFile
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.component import component


class ArtifactDir:
    def __init__(
        self, *, uri: str, files: dict[str, ArtifactFile], local: Path | None = None
    ) -> None:
        self.uri = uri
        self._files: dict[str, ArtifactFile] = {}
        for name, handle in files.items():
            self._files["/".join(component(part) for part in name.split("/"))] = handle
        self._local = local
        self._download: TemporaryDirectory | None = None

    @classmethod
    def from_path(cls, path: Path) -> ArtifactDir:
        if not path.is_dir():
            raise ArtifactError(f"Expected a directory: {path}")
        return cls(
            uri=path.absolute().as_uri(),
            local=path.absolute(),
            files={
                name: ArtifactFile.from_path(file)
                for name, file in sources(path).items()
            },
        )

    def open(self, name: str) -> BinaryIO:
        return self._files[name].open()

    def download(self) -> Path:
        if self._local is not None:
            return self._local
        self._download = TemporaryDirectory(prefix="dagnet-")
        root: Path = Path(self._download.name)
        try:
            for name, handle in self._files.items():
                output: Path = root / name
                output.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(handle.download(), output)
        except BaseException:
            self.close()
            raise
        self._local = root
        return root

    def close(self) -> None:
        if self._download is not None:
            self._download.cleanup()
            self._download = None
            self._local = None
