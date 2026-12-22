"""Verify a download in isolation before publishing its files to the location cache."""

import hashlib
import re
import shutil
import tarfile
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import BinaryIO
from uuid import UUID

import zstandard

from dagnet._native import save_snapshot
from dagnet.snapshots.constants import EXCLUDED, REQUIRED
from dagnet.snapshots.exceptions import SnapshotError
from dagnet.snapshots.models import Bundle


def install_bundle(
    *, source: Path, expected: Bundle, store: Path, location: UUID, snapshot: UUID
) -> Path:
    with TemporaryDirectory() as scratch, source.open("rb") as stream:
        if (
            source.stat().st_size != expected.size
            or hashlib.file_digest(stream, "sha256").hexdigest() != expected.code_hash
        ):
            raise SnapshotError(
                "Downloaded bundle does not match the published code hash"
            )
        stream.seek(0)
        project: Path = Path(scratch)
        try:
            files: list[Path] = _extract(stream=stream, project=project)
        except (tarfile.TarError, zstandard.ZstdError, EOFError) as error:
            raise SnapshotError("Invalid project archive") from error
        with (project / "uv.lock").open("rb") as lock:
            if hashlib.file_digest(lock, "sha256").hexdigest() != expected.env_hash:
                raise SnapshotError(
                    "Downloaded uv.lock does not match the published environment"
                )
        return Path(
            save_snapshot(project, store, (str(location), str(snapshot)), files)
        )


def _member_path(member: tarfile.TarInfo) -> Path:
    path: Path = Path(member.name)
    if (
        not member.isfile()
        or not path.parts
        or re.search(r"^/|[\\:]|(?:^|/)\.\.(?:/|$)", member.name)
        or EXCLUDED.intersection(path.parts)
    ):
        raise SnapshotError(f"Unsafe bundle member: {member.name}")
    return path


def _extract(*, stream: BinaryIO, project: Path) -> list[Path]:
    files: list[Path] = []
    with (
        zstandard.ZstdDecompressor().stream_reader(stream) as reader,
        tarfile.open(fileobj=reader, mode="r|") as archive,
    ):
        for member in archive:
            path: Path = _member_path(member)
            destination: Path = project / path
            destination.parent.mkdir(parents=True, exist_ok=True)
            with (
                archive.extractfile(member) as content,
                destination.open("xb") as output,
            ):
                shutil.copyfileobj(content, output)
            destination.chmod(0o555 if member.mode & 0o111 else 0o444)
            files.append(path)
    if any(Path(name) not in files for name in REQUIRED):
        raise SnapshotError("Incomplete project bundle")
    return files
