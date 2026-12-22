"""Capture the command's streams and diagnostics under its invocation identity."""

import sys
from collections.abc import Callable
from datetime import UTC, datetime
from pathlib import Path

from dagnet._native import (
    COMPUTE_LOG_FORMAT_VERSION,
    LocalFilesystemComputeLogStorage,
    redact_diagnostic_text,
)
from dagnet.diagnostics.models import DiagnosticRoutingOptions
from dagnet.runtime.compute_logs.main.run_with_compute_log_capture import (
    run_with_compute_log_capture,
)
from dagnet.runtime.compute_logs.models import CaptureMetadata
from dagnet.runtime.observability.models import ExecutionIdentity


def capture_command(
    *,
    project: Path,
    command: str,
    target: str,
    identity: ExecutionIdentity,
    operation: Callable[[], int],
) -> int:
    started: datetime = datetime.now(UTC)
    metadata: CaptureMetadata = CaptureMetadata(
        format_version=COMPUTE_LOG_FORMAT_VERSION,
        invocation_id=identity.invocation_id,
        command=command,
        project_dir=str(project),
        started_at=started,
        capture_date=started.date().isoformat(),
        target=target,
        run_id=identity.run_id,
    )
    storage: LocalFilesystemComputeLogStorage | None = None
    try:
        storage = LocalFilesystemComputeLogStorage(project_dir=project)
        storage.start_capture(metadata)
    except Exception as error:
        _failure(error=error, channel="capture_open")
        if storage is not None:
            try:
                storage.close()
            except Exception as close_error:
                _failure(error=close_error, channel="capture_close")
        return operation()
    return run_with_compute_log_capture(
        storage=storage,
        metadata=metadata,
        failure_callback=lambda error, channel: _failure(error=error, channel=channel),
        routing_options=DiagnosticRoutingOptions(project_roots=(str(project),)),
        operation=operation,
    )


def _failure(*, error: Exception, channel: str) -> None:
    print(
        f"Could not record {channel}: {redact_diagnostic_text(str(error))}",
        file=sys.stderr,
    )
