"""Retain separate command and diagnostic streams through a failed build."""

import json
import logging
import sys
from datetime import UTC, datetime
from pathlib import Path

import pytest

from dagnet._native import LocalFilesystemComputeLogStorage
from dagnet.diagnostics.main.log_sql import log_sql
from dagnet.runtime.compute_logs.classes.scoped_compute_log_capture import ScopedComputeLogCapture
from dagnet.runtime.compute_logs.models import CaptureMetadata, ComputeLogReadChunk
from dagnet.runtime.compute_logs.types import ComputeLogStream
from tests.e2e.src.dagnet.engine._test_types import MessageCase


@pytest.mark.parametrize(
    "test_case",
    [MessageCase("failed check", "check failed: balance")],
    ids=lambda case: case.description,
)
def test_given_verbose_output_when_a_check_fails_then_logs_are_complete_and_sql_is_private(
    tmp_path: Path, test_case: MessageCase, capsys: pytest.CaptureFixture[str]
) -> None:
    started: datetime = datetime.now(UTC)
    metadata: CaptureMetadata = CaptureMetadata(
        1, "orders_run", "build", str(tmp_path), started, started.date().isoformat()
    )
    storage: LocalFilesystemComputeLogStorage = LocalFilesystemComputeLogStorage(
        project_dir=tmp_path
    )
    storage.start_capture(metadata)
    errors: list[str] = []
    capture: ScopedComputeLogCapture = ScopedComputeLogCapture(
        storage=storage,
        metadata=metadata,
        failure_callback=lambda exc, channel: errors.append(f"{channel}: {exc}"),
    )
    output: str = "starting orders\n" + "row ✓\n" * 12000 + "finished orders\n"

    def build() -> int:
        print(output, end="", flush=True)
        log_sql(
            logger=logging.getLogger("dagnet.orders"),
            sql="select 'private_orders'",
            action="submit",
        )
        print("check failed: balance", file=sys.stderr)
        return 1

    assert capture.run(operation=build) == 1
    assert not errors
    stdout, stderr = capsys.readouterr()
    assert stdout == output
    assert stderr == test_case.expected_message + "\n"
    reader: LocalFilesystemComputeLogStorage = LocalFilesystemComputeLogStorage(
        project_dir=tmp_path
    )
    streams: dict[ComputeLogStream, ComputeLogReadChunk] = {
        stream: reader.read(invocation_id=metadata.invocation_id, stream=stream)
        for stream in ComputeLogStream
    }
    reader.close()
    assert all(chunk.is_complete for chunk in streams.values())
    assert streams[ComputeLogStream.STDOUT].data == output.encode()
    assert streams[ComputeLogStream.STDERR].data == stderr.encode()
    diagnostics: bytes = streams[ComputeLogStream.DIAGNOSTICS].data
    assert b"private_orders" not in diagnostics
    assert b"submit" in diagnostics
    assert all(json.loads(line) for line in diagnostics.splitlines())
