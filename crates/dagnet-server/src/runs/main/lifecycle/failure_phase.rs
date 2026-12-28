//! `failure_phase`: a failure phase as a task process reports it: kept only as a short lowercase token, so it can't carry text.

use crate::runs::_helpers::lifecycle::error_text::is_phase_token;
use serde::{Deserialize, Deserializer};

/// A failure phase as a task process reports it: kept only as a short lowercase token, so it can't carry text.
pub fn failure_phase<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.filter(|phase| is_phase_token(phase)))
}
