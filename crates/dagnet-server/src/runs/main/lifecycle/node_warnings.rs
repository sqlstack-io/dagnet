//! `node_warnings`: a node's warnings as a task process reports them, bounded again whoever sends them.

use dagnet_core::redaction::main::bounded_warnings::bounded_warnings;
use serde::{Deserialize, Deserializer};

/// A node's warnings as a task process reports them, bounded again whoever sends them.
pub fn node_warnings<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    Ok(bounded_warnings(
        Option::<Vec<String>>::deserialize(deserializer)?.unwrap_or_default(),
    ))
}
