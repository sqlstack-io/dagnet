//! Only an explicit `--host` lets the sign-in-free API leave loopback.

use crate::argv::main::text::text;
use crate::argv::models::Namespace;

/// Only an explicit `--host` lets the sign-in-free API leave loopback.
pub fn listens_beyond_loopback(namespace: &Namespace) -> bool {
    text(namespace, "control_host").is_some()
}
