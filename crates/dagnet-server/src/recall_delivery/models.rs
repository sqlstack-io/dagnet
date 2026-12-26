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
