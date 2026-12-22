"""Diagnostics logging configuration entrypoint."""

from __future__ import annotations

from dagnet.diagnostics.classes.invocation_diagnostic_routing import (
    InvocationDiagnosticRouting,
)
from dagnet.diagnostics.models import DiagnosticHost, DiagnosticRoutingOptions


def configure_diagnostics(
    *,
    debug: bool,
    host: DiagnosticHost = DiagnosticHost(),
    use_color: bool = False,
    invocation_id: str = "programmatic",
    project_roots: tuple[str, ...] = (),
) -> InvocationDiagnosticRouting:
    """Create an explicit scoped diagnostic routing context."""

    return InvocationDiagnosticRouting(
        invocation_id=invocation_id,
        options=DiagnosticRoutingOptions(
            debug_console=debug,
            host=host,
            use_color=use_color,
            project_roots=project_roots,
        ),
    )
