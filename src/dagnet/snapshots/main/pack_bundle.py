"""Build reproducible project archives independently of Git history and timestamps."""

import hashlib
import os
import tarfile
from pathlib import Path

import zstandard

from dagnet.snapshots.constants import LAYOUT
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main._open_source import open_source
from dagnet.snapshots.main._project_files import project_files
from dagnet.snapshots.models import Bundle, ProjectLayout


def pack_bundle(*, root: Path, output: Path, layout: ProjectLayout = LAYOUT) -> Bundle:
    root = root.resolve()
    files: list[Path] = project_files(root=root, layout=layout)
    for required in layout.required:
        if Path(required) not in files:
            raise SnapshotError(f"Missing {required} in published project")
    with open_source(root=root, path=Path("uv.lock")) as reader:
        lock: bytes = reader.read()
    with (
        output.open("xb") as stream,
        zstandard.ZstdCompressor().stream_writer(stream) as compressed,
        tarfile.open(mode="w|", fileobj=compressed) as archive,
    ):
        for path in files:
            with open_source(root=root, path=path) as reader:
                metadata: os.stat_result = os.fstat(reader.fileno())
                info: tarfile.TarInfo = tarfile.TarInfo(path.as_posix())
                info.size = metadata.st_size
                info.mode = 0o755 if metadata.st_mode & 0o111 else 0o644
                archive.addfile(info, reader)
    with open_source(root=root, path=Path("uv.lock")) as reader:
        if lock != reader.read():
            raise SnapshotError("uv.lock changed while packaging the snapshot")
    with output.open("rb") as bundle:
        return Bundle(
            hashlib.file_digest(bundle, "sha256").hexdigest(),
            hashlib.sha256(lock).hexdigest(),
            output.stat().st_size,
        )
