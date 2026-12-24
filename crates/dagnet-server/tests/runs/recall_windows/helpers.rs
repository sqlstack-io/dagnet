//! A day of Recall delivery listings and the run ends their windows read.

use chrono::{DateTime, TimeDelta, Utc};
use dagnet_server::runs::main::recall_delivery::listed_ranges::listed_ranges;
use dagnet_server::runs::types::EndedRange;

/// The server's run log retention a day of slice listings runs under, long enough that its prune edge lies before every store's retention.
const SLICE_RUN_LOG_DAYS: u16 = 365;

/// The ends among `ends` that none of a day's listings reads, with one listing each `interval` from `day` plus `offset` and the store keeping `retention`.
pub(crate) fn unread_on_day(
    (day, offset, interval): (DateTime<Utc>, TimeDelta, TimeDelta),
    retention: TimeDelta,
    ends: &[DateTime<Utc>],
) -> Vec<DateTime<Utc>> {
    let ranges: Vec<EndedRange> = (0..TimeDelta::days(1).num_seconds() / interval.num_seconds())
        .flat_map(|pass| {
            let listed_at = day + offset + interval * i32::try_from(pass).expect("pass");
            listed_ranges(listed_at, listed_at - retention, Some(SLICE_RUN_LOG_DAYS))
        })
        .collect();
    ends.iter()
        .copied()
        .filter(|end| !ranges.iter().any(|range| range_holds(range, *end)))
        .collect()
}

/// Whether `range` holds the run end `at`.
fn range_holds((start, end): &EndedRange, at: DateTime<Utc>) -> bool {
    *start <= at && end.is_none_or(|end| at < end)
}

/// Run ends every `step_seconds` from an hour after the oldest a store keeping `retention_days` holds on `day` to three hours before `day`.
pub(crate) fn run_ends(
    day: DateTime<Utc>,
    retention_days: i64,
    step_seconds: usize,
) -> Vec<DateTime<Utc>> {
    let oldest = day - TimeDelta::days(retention_days) + TimeDelta::hours(1);
    (0..(day - TimeDelta::hours(3) - oldest).num_seconds())
        .step_by(step_seconds)
        .map(|offset| oldest + TimeDelta::seconds(offset))
        .collect()
}
