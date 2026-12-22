"""Open only regular files below a pinned checkout directory."""

import os
import stat
from contextlib import ExitStack
from pathlib import Path
from typing import BinaryIO
from dagnet.snapshots.exceptions import SnapshotError


def open_source(*, root: Path, path: Path) -> BinaryIO:
    """Pin checkout directories so concurrent link changes cannot redirect reads."""
    try:
        if os.open not in os.supports_dir_fd:
            source: Path = root / path
            reader: BinaryIO = source.open("rb")
            try:
                if _windows_handle_path(reader) != source:
                    raise SnapshotError(f"Snapshot file changed: {path}")
            except BaseException:
                reader.close()
                raise
            return reader
        with ExitStack() as stack:
            parent: int | None = None
            for part in (*root.parts, *path.parts[:-1]):
                parent = os.open(part, os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=parent)
                stack.callback(os.close, parent)
            fd: int = os.open(
                path.name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=parent
            )
            if not stat.S_ISREG(os.fstat(fd).st_mode):
                os.close(fd)
                raise SnapshotError(f"Expected a regular file: {path}")
            return os.fdopen(fd, "rb")
    except OSError as error:
        raise SnapshotError(f"Cannot open snapshot file {path}: {error}") from error


def _windows_handle_path(reader: BinaryIO) -> Path:
    """Check the file actually opened, independent of later junction changes."""
    import ctypes
    import msvcrt

    handle: ctypes.c_void_p = ctypes.c_void_p(msvcrt.get_osfhandle(reader.fileno()))
    buffer: ctypes.Array = ctypes.create_unicode_buffer(32768)
    size: int = ctypes.windll.kernel32.GetFinalPathNameByHandleW(
        handle, buffer, len(buffer), 0
    )
    if not 0 < size < len(buffer):
        raise SnapshotError("Cannot verify snapshot file path")
    return Path(buffer.value.replace("\\\\?\\UNC\\", "\\\\", 1).removeprefix("\\\\?\\"))
