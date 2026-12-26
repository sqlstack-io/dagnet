//! A pass's report from what it counted.

use dagnet_core::redaction::main::redact_error_text::redact_error_text;

use crate::recall_delivery::constants::RECALL_DELIVERY_ERROR_CHARACTERS;
use crate::recall_delivery::models::{DeliveryTally, RecallDeliveryReport};

/// The pass's report from what it counted, with its error, if any, redacted and bounded.
pub(crate) fn report(tally: DeliveryTally, error: Option<&str>) -> RecallDeliveryReport {
    RecallDeliveryReport {
        missing: tally.missing,
        run_log_days: tally.run_log_days,
        since: tally.since,
        oldest_missing_at: tally.oldest_missing_at,
        delivered: tally.delivered,
        incomplete: tally.incomplete,
        error: error.map(|error| {
            redact_error_text(error)
                .chars()
                .take(RECALL_DELIVERY_ERROR_CHARACTERS)
                .collect()
        }),
    }
}

/// Whether a report leaves out a count of none.
pub(crate) const fn is_zero(count: &u64) -> bool {
    *count == 0
}
