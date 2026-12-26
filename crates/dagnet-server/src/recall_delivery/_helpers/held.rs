//! What a stored delivery report shows about a run that retention deletes: whether its pass listed the run and found it in the store.

use chrono::Utc;
use chrono::{DateTime, TimeDelta};

use crate::recall_delivery::constants::RECALL_DELIVERY_REPLY_SECONDS;
use crate::recall_delivery::models::StoredRecallReport;
use crate::runs::constants::{RECALL_DELIVERY_PRUNE_EDGE_HOURS, RECALL_DELIVERY_PRUNE_LAG_HOURS};
use crate::runs::main::recall_delivery::previous_slice::previous_slice;

/// When the report's pass listed its runs at the latest: its reply bound before the report arrived, so a run that ended after that may have been missing from its listing.
fn listed_by(report: &StoredRecallReport) -> DateTime<Utc> {
    report.occurred_at - TimeDelta::seconds(i64::from(RECALL_DELIVERY_REPLY_SECONDS))
}

/// Whether the report's pass listed the run near its prune date and counted no missing run that ended as early as it did. A pass that names the server's `run_log_days` it listed with read the runs near their prune date only from just before that cutoff up to the edge past it; one that names none listed every run.
pub(crate) fn held(report: &StoredRecallReport, ended_at: DateTime<Utc>) -> bool {
    let listed_by: DateTime<Utc> = listed_by(report);
    if listed_by <= ended_at {
        return false;
    }
    report
        .payload
        .report
        .health
        .run_log_days
        .is_none_or(|days| {
            let kept = TimeDelta::days(i64::from(days));
            ended_at
                >= report.occurred_at - kept - TimeDelta::hours(RECALL_DELIVERY_PRUNE_LAG_HOURS)
                && ended_at < listed_by - kept + TimeDelta::hours(RECALL_DELIVERY_PRUNE_EDGE_HOURS)
        })
        && had(report, ended_at)
}

/// Whether the report's pass, having listed the run, counted no missing run that ended as early as it did.
pub(crate) fn had(report: &StoredRecallReport, ended_at: DateTime<Utc>) -> bool {
    report
        .payload
        .report
        .health
        .oldest_missing_at
        .is_none_or(|oldest| oldest > ended_at)
}

/// Whether the report's rolling listing read the run in the slice before its own and counted no missing run that ended as early as it did.
pub(crate) fn read_in_slice(report: &StoredRecallReport, ended_at: DateTime<Utc>) -> bool {
    let health = &report.payload.report.health;
    let (Some(since), Some(_)) = (health.since, health.run_log_days) else {
        return false;
    };
    since <= ended_at
        && ended_at < listed_by(report)
        && previous_slice(report.occurred_at, since)
            .is_some_and(|(start, end)| start <= ended_at && ended_at < end)
        && had(report, ended_at)
}
