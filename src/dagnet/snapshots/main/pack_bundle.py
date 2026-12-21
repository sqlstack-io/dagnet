"""Build reproducible project archives independently of Git history and timestamps."""

import hashlib
import tarfile
from pathlib import Path

import zstandard

from dagnet.snapshots.constants import REQUIRED
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.main._project_files import project_files
from dagnet.snapshots.models import Bundle


def pack_bundle(*, root: Path, output: Path) -> Bundle:
    root = root.resolve()
    files: list[Path] = project_files(root)
    for required in REQUIRED:
        if Path(required) not in files:
            raise SnapshotError(f"Missing {required} in published project")
    lock: bytes = (root / "uv.lock").read_bytes()
    with (
        output.open("xb") as stream,
        zstandard.ZstdCompressor().stream_writer(stream) as compressed,
        tarfile.open(mode="w|", fileobj=compressed) as archive,
    ):
        for path in files:
            source: Path = root / path
            info: tarfile.TarInfo = tarfile.TarInfo(path.as_posix())
            info.size = source.stat().st_size
            info.mode = 0o755 if source.stat().st_mode & 0o111 else 0o644
            with source.open("rb") as reader:
                archive.addfile(info, reader)
    if lock != (root / "uv.lock").read_bytes():
        raise SnapshotError("uv.lock changed while packaging the snapshot")
    with output.open("rb") as bundle:
        return Bundle(
            hashlib.file_digest(bundle, "sha256").hexdigest(),
            hashlib.sha256(lock).hexdigest(),
            output.stat().st_size,
        )
