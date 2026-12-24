use crate::store_test_types::Backend;
use dagnet_server::declarations::models::PoolSlots;
use dagnet_server::groups::models::RunStatus;
use dagnet_server::runs::models::{NodeOutcome, RunOutcome, RunReasonCode, RunRetry, StaleRead};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(crate) struct RunCoreTestCase {
    pub(crate) description: &'static str,
    pub(crate) outcome: RunOutcome,
    pub(crate) expected_status: &'static str,
}

/// A run whose changes arrive in two batches while the store clock stands still.
pub(crate) struct RunStampsTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// Microseconds after the store clock of each of the run's events, in storage order.
    pub(crate) expected_offsets: &'static [i64],
}

pub(crate) struct FakeHost;

/// A plain run of `selection` at one location target.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct FakeRequest {
    pub(crate) run_id: Uuid,
    pub(crate) snapshot_id: Uuid,
    pub(crate) location_id: Uuid,
    pub(crate) target: String,
    pub(crate) selection: BTreeSet<String>,
    pub(crate) requested_by: String,
    #[serde(default)]
    pub(crate) pools: BTreeMap<String, PoolSlots>,
    #[serde(default)]
    pub(crate) retry: Option<RunRetry>,
    #[serde(default)]
    pub(crate) stale_reads: Vec<StaleRead>,
}

/// The changes the core itself makes, and the ones a worker reports in these tests.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FakeChange {
    Started,
    NodeFinished {
        node_key: String,
        outcome: NodeOutcome,
        error_message: Option<String>,
        phase: Option<String>,
    },
    Unresponsive,
    Recovered,
    CancelRequested {
        actor: String,
        reason: String,
    },
    ForceCancelRequested {
        actor: String,
        reason: String,
    },
    AuditFailuresIgnored {
        count: u32,
    },
    StatementsConfirmedStopped {
        node_keys: BTreeSet<String>,
    },
    Finished {
        outcome: RunOutcome,
        reason: String,
        reason_code: Option<RunReasonCode>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct FakeChangeRequest {
    pub(crate) event_id: Uuid,
    pub(crate) run_id: Uuid,
    pub(crate) claim_id: Option<Uuid>,
    pub(crate) change: FakeChange,
}

#[derive(Debug, Serialize)]
pub(crate) struct FakeClaim {
    pub(crate) claim_id: Uuid,
    pub(crate) request: FakeRequest,
}

/// A run as listings read it.
#[derive(Debug, Deserialize)]
pub(crate) struct FakeRecord {
    pub(crate) run_id: Uuid,
    pub(crate) status: RunStatus,
    #[serde(default)]
    pub(crate) parent_run_id: Option<Uuid>,
    #[serde(default)]
    pub(crate) last_event_storage_id: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct FakeNode {
    pub(crate) node_key: String,
    pub(crate) status: String,
}

pub(crate) struct FakeNodes {
    pub(crate) run_id: Uuid,
    pub(crate) nodes: Vec<FakeNode>,
}

pub(crate) struct ShownGenerationsTestCase {
    pub(crate) description: &'static str,
    /// The generation of the name the run was queued on, when a newer one was published before it started.
    pub(crate) queued_on: Option<i64>,
    pub(crate) expected_generations: (Option<&'static str>, Option<i64>, Option<i64>),
}

pub(crate) struct RecallSliceCoverageTestCase {
    pub(crate) description: &'static str,
    pub(crate) retention_days: i64,
    pub(crate) pass_offset_seconds: i64,
    pub(crate) pass_interval_seconds: i64,
    pub(crate) run_step_seconds: usize,
    pub(crate) expected_unread: &'static [&'static str],
}

pub(crate) struct RecallWindowBoundsTestCase {
    pub(crate) description: &'static str,
    pub(crate) listed_at: chrono::DateTime<chrono::Utc>,
    pub(crate) since: chrono::DateTime<chrono::Utc>,
    pub(crate) expected_ranges: Vec<dagnet_server::runs::types::EndedRange>,
}
