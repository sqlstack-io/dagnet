//! Domain-agnostic foundations: SHA-256 hex digests, Python-compatible text, a `json.dumps`-exact emitter and POSIX paths.

#![forbid(unsafe_code)]

pub mod command_output;
pub mod compute_logs;
pub mod diagnostic_routing;
pub mod digest;
pub mod json;
pub mod lifecycle_events;
pub mod posix_path;
pub mod redaction;
pub mod snapshot;
pub mod templates;
pub mod text;
