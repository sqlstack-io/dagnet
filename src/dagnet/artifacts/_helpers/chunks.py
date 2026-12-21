"""Hash the same bounded chunks that the backend consumes."""

from __future__ import annotations

from collections.abc import Callable, Iterator
from typing import BinaryIO

from dagnet.artifacts.constants import CHUNK_SIZE


def chunks(*, stream: BinaryIO, consume: Callable[[bytes], None]) -> Iterator[bytes]:
    while chunk := stream.read(CHUNK_SIZE):
        consume(chunk)
        yield chunk
