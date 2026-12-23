//! `internal_logger`: whether a logger name belongs to the host.

use crate::diagnostic_routing::models::DiagnosticNames;

/// Whether `name` is the host's root logger, one of its children or another internal logger.
#[must_use]
pub fn internal_logger(names: &DiagnosticNames, name: &str) -> bool {
    name == names.logger_root
        || name.starts_with(names.logger_prefix)
        || names.internal_loggers.contains(&name)
}
