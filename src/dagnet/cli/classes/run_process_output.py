"""Send bounded records over the supervisor pipe, keeping stdout for the report."""

import io
import json
import logging
import sys
from collections.abc import Iterator
from contextlib import contextmanager, redirect_stderr, redirect_stdout
from types import SimpleNamespace

from dagnet.diagnostics.classes.diagnostics_console_formatter import DiagnosticsConsoleFormatter
from dagnet.diagnostics.classes.dynamic_stderr_handler import DynamicStderrHandler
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
                config=args.config,
            ) as args.target_config,
            RunProcessOutput._streams(supervised),
        ):
            logger: logging.Logger = logging.getLogger("dagnet.node")
            level: int = logger.level
            handler: DynamicStderrHandler = DynamicStderrHandler()
            handler.setFormatter(DiagnosticsConsoleFormatter())
            logger.setLevel(logging.INFO)
            logger.addHandler(handler)
            try:
                yield
            finally:
                logger.removeHandler(handler)
                logger.setLevel(level)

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
