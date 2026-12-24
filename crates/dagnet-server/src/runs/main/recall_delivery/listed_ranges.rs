//! `listed_ranges`: the ranges of run ends a Recall delivery listing reads.

use chrono::{DateTime, Utc};

use crate::runs::_helpers::recall_delivery::windows::rolling_ranges;
use crate::runs::types::EndedRange;

/// The disjoint ranges, earliest first, of the runs that ended since `since` which a listing at `listed_at` reads: all of them without `run_log_days`, or when a request names a time the calendar cannot step from; with it, those that ended in the last hours, the slice the time of day picks of the run ends the day's listings cover with the slice before it, and those near the server's run log cutoff. The day's slices split the ends from its first listing's `since` to its end, so each run in the store's retention falls in one slice a day, which the next listing also reads when one is late or skipped.
pub fn listed_ranges(
    listed_at: DateTime<Utc>,
    since: DateTime<Utc>,
    run_log_days: Option<u16>,
) -> Vec<EndedRange> {
    run_log_days
        .and_then(|days| rolling_ranges(listed_at, since, days))
        .unwrap_or_else(|| vec![(since, None)])
}
