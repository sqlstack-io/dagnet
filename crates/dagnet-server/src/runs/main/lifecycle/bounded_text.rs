//! `bounded_text`: text a task process reports, redacted and bounded like a node's error.

use dagnet_core::redaction::main::redact_error_text::redact_error_text;
use serde::{Deserialize, Deserializer};

/// Text a task process reports, redacted and bounded like a node's error.
pub fn bounded_text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(redact_error_text(&String::deserialize(deserializer)?))
}
