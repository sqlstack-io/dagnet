"""Send bounded records over the supervisor pipe, keeping stdout for the report."""

import io
import json
import sys
from collections.abc import Iterator
from contextlib import contextmanager, redirect_stderr, redirect_stdout
from types import SimpleNamespace

from dagnet.engine.classes.node_output import NodeOutput


class RunProcessOutput(io.RawIOBase):
    @staticmethod
    @contextmanager
    def scope(
        *, args: SimpleNamespace, run_id: str, supervised: bool
    ) -> Iterator[None]:
        with (
            NodeOutput.run_scope(
                run_id=run_id,
                target=args.target,
                config=args.config["targets"][args.target],
            ) as args.target_config,
            RunProcessOutput._streams(supervised),
        ):
            yield

    @staticmethod
    @contextmanager
    def _streams(supervised: bool) -> Iterator[None]:
        if not supervised:
            yield
            return
        with (
            redirect_stdout(
                io.TextIOWrapper(
                    RunProcessOutput("stdout"), encoding="utf-8", write_through=True
                )
            ),
            redirect_stderr(
                io.TextIOWrapper(
                    RunProcessOutput("stderr"), encoding="utf-8", write_through=True
                )
            ),
        ):
            yield

    def __init__(self, stream: str) -> None:
        self.stream: str = stream

    def writable(self) -> bool:
        return True

    def write(self, data: bytes) -> int:
        node: str = NodeOutput.current.get()
        for offset in range(0, len(data), 512):
            record: str = json.dumps(
                [node, self.stream, list(data[offset : offset + 512])],
                separators=(",", ":"),
            )
            sys.__stderr__.buffer.write(b"\x1edgn" + record.encode() + b"\n")
        sys.__stderr__.buffer.flush()
        return len(data)
