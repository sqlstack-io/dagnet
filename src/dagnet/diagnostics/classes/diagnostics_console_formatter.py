"""Diagnostics console formatter."""

from __future__ import annotations

import logging

from dagnet._native import redact_diagnostic_text


class DiagnosticsConsoleFormatter(logging.Formatter):
    """Format diagnostics records for --debug stderr output."""

    def __init__(self, *, use_color: bool = False) -> None:
        super().__init__()
        self._use_color: bool = use_color

    def format(self, record: logging.LogRecord) -> str:
        level: str = record.levelname
        if self._use_color:
            color: int = (
                31
                if record.levelno >= logging.ERROR
                else 33
                if record.levelno >= logging.WARNING
                else 36
            )
            level = f"\033[{color}m{level}\033[0m"
        return redact_diagnostic_text(f"{level} {record.name}: {super().format(record)}")
