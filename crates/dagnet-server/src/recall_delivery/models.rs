use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// What a location's newest pass of copying finished runs' Recall into the target's own store found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RecallDeliveryReport {
    /// Invocations the pass listed that the store lacked when it ended.
    pub missing: u64,
    /// The server's `run_log_days` the pass's listing windows came from; absent from reports of passes that listed every run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_log_days: Option<u16>,
    /// Where the store's retention began for the pass's listing, which places the daily slice it read; absent from reports of locations that do not send it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<DateTime<Utc>>,
    /// When the run of the oldest of those ended; the server prunes it by that time plus its run log retention.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oldest_missing_at: Option<DateTime<Utc>>,
    /// Invocations the pass copied.
    pub delivered: u64,
    /// Of those, invocations whose worker never recorded their header, copied with a stand-in; absent when none.
    #[serde(
        default,
        skip_serializing_if = "crate::recall_delivery::_helpers::report::is_zero"
    )]
    pub incomplete: u64,
    /// Why the pass stopped early, redacted and bounded; absent when it finished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// What a delivery pass has counted so far: listed invocations the store lacks, when the oldest of their runs ended, and the invocations it copied, with how many of those got a stand-in header.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DeliveryTally {
    pub(crate) missing: u64,
    pub(crate) run_log_days: Option<u16>,
    pub(crate) since: Option<DateTime<Utc>>,
    pub(crate) oldest_missing_at: Option<DateTime<Utc>>,
    pub(crate) delivered: u64,
    pub(crate) incomplete: u64,
}

/// A target whose Recall delivery needs attention: runs that waited too long for its store, or passes that keep failing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RecallBacklog {
    pub location_id: uuid::Uuid,
    pub location_name: String,
    pub target: String,
    /// Finished-run invocations the store lacked at the newest pass that counted; absent when no pass counted.
    pub missing: Option<u64>,
    /// When the oldest of them ended.
    pub oldest_missing_at: Option<DateTime<Utc>>,
    /// Since when no pass has succeeded, while passes fail.
    pub failing_since: Option<DateTime<Utc>>,
    /// Why the newest pass stopped, when it did.
    pub error: Option<String>,
    /// When the newest report arrived.
    pub reported_at: DateTime<Utc>,
    /// When the server prunes the oldest waiting run.
    pub prunes_at: Option<DateTime<Utc>>,
    /// Whether that run has waited half its retention, so it is soon lost.
    pub prune_soon: bool,
}

/// One target's delivery reports in the window: its newest, its newest that counted the store, when a pass last succeeded and when the first arrived.
#[derive(Debug, Deserialize)]
pub(crate) struct RecallDeliveryTarget {
    pub(crate) location_id: uuid::Uuid,
    pub(crate) target: String,
    pub(crate) latest_id: i64,
    pub(crate) counted_id: Option<i64>,
    pub(crate) succeeded_at: Option<DateTime<Utc>>,
    pub(crate) first_at: DateTime<Utc>,
}

/// A stored delivery report and when it arrived.
#[derive(Debug, Deserialize)]
pub(crate) struct StoredRecallReport {
    pub(crate) occurred_at: DateTime<Utc>,
    pub(crate) payload: RecallReportPayload,
}

/// A stored location report's payload, of which a backlog read needs only the delivery report.
#[derive(Debug, Deserialize)]
pub(crate) struct RecallReportPayload {
    pub(crate) report: RecallReportBody,
}

/// A location report, of which a backlog read needs only its health.
#[derive(Debug, Deserialize)]
pub(crate) struct RecallReportBody {
    pub(crate) health: RecallDeliveryReport,
}

/// A finished run of a target that copies Recall to its own store, which the server's retention is deleting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpiredRun {
    pub location_id: uuid::Uuid,
    pub target: String,
    pub run_id: uuid::Uuid,
    pub job_key: String,
    pub ended_at: DateTime<Utc>,
}

/// A target's runs that retention deleted before its Recall store held them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RecallLoss {
    pub location_id: uuid::Uuid,
    pub location_name: String,
    pub target: String,
    pub runs: u64,
    /// When the newest of them ended.
    pub latest_ended_at: DateTime<Utc>,
}

/// A stored lost-run event, of which a losses read needs the target and when the run ended.
#[derive(Debug, Deserialize)]
pub(crate) struct StoredRunLost {
    pub(crate) payload: RunLostPayload,
}

/// A lost-run event's payload.
#[derive(Debug, Deserialize)]
pub(crate) struct RunLostPayload {
    pub(crate) platform: RunLostEvent,
}

/// The lost run's location, target and end.
#[derive(Debug, Deserialize)]
pub(crate) struct RunLostEvent {
    pub(crate) location_id: uuid::Uuid,
    pub(crate) target: String,
    pub(crate) ended_at: DateTime<Utc>,
}
