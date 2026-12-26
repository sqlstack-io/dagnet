//! The interval a location's environment sets between delivery passes.

use dagnet_store::store::errors::ControlError;

use crate::recall_delivery::constants::RECALL_DELIVERY_MAX_SECONDS;

/// The interval `variable` sets between delivery passes, if any: whole seconds from 1 up to the longest that still reads every daily slice.
pub fn recall_delivery_seconds(
    variable: &str,
    value: Result<String, std::env::VarError>,
) -> Result<Option<u64>, ControlError> {
    let invalid = || {
        ControlError::Invalid(format!(
            "{variable} must be a whole number of seconds from 1 to {RECALL_DELIVERY_MAX_SECONDS}; \
             passes further apart skip runs when copying them to the target's Recall store"
        ))
    };
    match value {
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(invalid()),
        Ok(text) => text
            .parse::<u64>()
            .map_err(|_| invalid())
            .and_then(|seconds| {
                (1..=RECALL_DELIVERY_MAX_SECONDS)
                    .contains(&seconds)
                    .then_some(Some(seconds))
                    .ok_or_else(invalid)
            }),
    }
}
