"""Structured diagnostics result models."""

from __future__ import annotations

import logging
from collections.abc import Callable
from dataclasses import dataclass

from dagnet._native import (
    SQL_PRIVATE_RECORD_FIELD,
    SQL_TEXT_FIELD,
    compute_diagnostic_log_fields,
    debug_event_record_fields,
    route_diagnostic_log_record,
    sql_log_record,
)


@dataclass(frozen=True)
class ProcessResourceUsage:
    """Process resource deltas for one command invocation."""

    wall_seconds: float
    user_cpu_seconds: float
    system_cpu_seconds: float
    max_rss_bytes: int | None


@dataclass(frozen=True)
class DiagnosticHost:
    """Keep each host's native record encoding and redaction policy together."""

    loggers: tuple[str, ...] = ("dagnet",)
    sql_field: str = SQL_TEXT_FIELD
    private_field: str = SQL_PRIVATE_RECORD_FIELD
    sql_record: Callable[..., tuple[str, dict[str, object]]] = sql_log_record
    debug_fields: Callable[..., dict[str, object]] = debug_event_record_fields
    diagnostic_fields: Callable[..., dict[str, object] | None] = compute_diagnostic_log_fields
    route_record: Callable[..., dict[str, object] | None] = route_diagnostic_log_record
    console: Callable[..., logging.Handler] | None = None


@dataclass(frozen=True)
class DiagnosticRoutingOptions:
    """Policy for one invocation's diagnostic destinations."""

    debug_console: bool = False
    use_color: bool = False
    include_sql_text: bool = False
    project_roots: tuple[str, ...] = ()
    host: DiagnosticHost = DiagnosticHost()
