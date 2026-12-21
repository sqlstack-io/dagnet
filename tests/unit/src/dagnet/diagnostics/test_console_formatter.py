"""Tests for the diagnostics console formatter when given host duration fields."""

from __future__ import annotations

import logging

import pytest

from dagnet.diagnostics.classes.diagnostics_console_formatter import (
    DiagnosticsConsoleFormatter,
)
from tests.unit.src.dagnet.diagnostics._test_types import ConsoleDurationTestCase


@pytest.mark.parametrize(
    "test_case",
    [
        ConsoleDurationTestCase(
            description="small duration rounds like Python",
            subject="model",
            duration_ms=1005,
            expected_line="INFO dagnet.exec: done",
        ),
        ConsoleDurationTestCase(
            description="duration above 2**63 formats like Python",
            subject="model",
            duration_ms=2**70,
            expected_line="INFO dagnet.exec: done",
        ),
        ConsoleDurationTestCase(
            description="negative duration below -2**63 formats like Python",
            subject="model",
            duration_ms=-(2**80),
            expected_line="INFO dagnet.exec: done",
        ),
        ConsoleDurationTestCase(
            description="bool duration is an int",
            subject="model",
            duration_ms=True,
            expected_line="INFO dagnet.exec: done",
        ),
        ConsoleDurationTestCase(
            description="non-integer duration is ignored",
            subject="model",
            duration_ms=1.5,
            expected_line="INFO dagnet.exec: done",
        ),
        ConsoleDurationTestCase(
            description="non-string subject ignores an oversized duration",
            subject=5,
            duration_ms=2**70,
            expected_line="INFO dagnet.exec: done",
        ),
        ConsoleDurationTestCase(
            description="duration too large for a float is omitted instead of raising",
            subject="model",
            duration_ms=10**400,
            expected_line="INFO dagnet.exec: done",
        ),
    ],
    ids=lambda case: case.description,
)
def test_given_duration_field_when_formatting_console_line_then_ignores_host_only_fields(
    test_case: ConsoleDurationTestCase,
) -> None:
    record: logging.LogRecord = logging.makeLogRecord(
        {
            "name": "dagnet.exec",
            "levelname": "INFO",
            "msg": "done",
            "dagnet_subject": test_case.subject,
            "dagnet_duration_ms": test_case.duration_ms,
        }
    )

    line: str = DiagnosticsConsoleFormatter().format(record)

    assert line == test_case.expected_line, test_case.description
