use crate::store_test_types::Backend;
use dagnet_server::declarations::models::JobConcurrencySlots;
use dagnet_server::groups::models::{JobGroupDefinition, RunStatus};
use dagnet_server::lost_runs::models::ConfirmedFrom;
use dagnet_server::run_process::models::RunProcessSignal;
use dagnet_server::runs::models::{
    NodeOutcome, NodeWait, RunOutcome, RunProcessStop, RunReasonCode, RunRetry, StaleRead,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(crate) struct StoredReasonTestCase {
    pub(crate) description: &'static str,
    pub(crate) stored: &'static str,
    pub(crate) expected_code: &'static str,
}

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
    /// Higher runs are admitted first.
    #[serde(default)]
    pub(crate) priority: i64,
    /// The job the run runs, if any.
    #[serde(default)]
    pub(crate) job_key: Option<String>,
    #[serde(default)]
    pub(crate) job_concurrency_limits: BTreeMap<String, JobConcurrencySlots>,
    #[serde(default)]
    pub(crate) retry: Option<RunRetry>,
    #[serde(default)]
    pub(crate) stale_reads: Vec<StaleRead>,
    /// The group a group run runs; none for every other run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<JobGroupDefinition<()>>,
    /// The group run this run is a member of, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) parent_run_id: Option<Uuid>,
    /// Whether the run waits while another run of its job runs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) exclusive: bool,
    /// Which try of its group member this run is, when it retries one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) member_attempt: Option<u8>,
    /// The run this one reruns, such as the member try a retry supersedes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rerun_of_run_id: Option<Uuid>,
    /// The first run of the chain of retries this run belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chain_run_id: Option<Uuid>,
    /// What started the run; a person when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) origin: Option<dagnet_server::runs::models::RunOrigin>,
}

/// The changes the core itself makes, and the ones a run process reports in these tests.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FakeChange {
    Launched {
        container_id: Option<String>,
    },
    LaunchFailed {
        code: String,
    },
    Started,
    NodeStarted {
        node_key: String,
    },
    NodeStopping {
        node_key: String,
        grace_seconds: u32,
    },
    NodeFinished {
        node_key: String,
        outcome: NodeOutcome,
        error_message: Option<String>,
        phase: Option<String>,
        /// The failed node a skipped one was blocked by.
        #[serde(default)]
        skipped_because_of: Option<String>,
        /// The code a failed node ended with, such as `R015` for a node a lost run may still write.
        #[serde(default)]
        error_code: Option<String>,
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
        actor: String,
        from: ConfirmedFrom,
        node_keys: BTreeSet<String>,
    },
    /// The scheduler's mark that the run process is gone.
    RunProcessLost {
        run_process_id: Uuid,
        exit_code: Option<i64>,
    },
    /// The warehouse user the run process connected as.
    WarehouseUser {
        user: String,
    },
    /// How many statements the run sent without its run tag so far.
    UntaggedStatements {
        count: u32,
    },
    /// When the warehouse itself stops every statement the run sends.
    WarehouseDeadline {
        at: chrono::DateTime<chrono::Utc>,
    },
    ClaimsReleased {
        node_keys: BTreeSet<String>,
    },
    RunProcessSignalled {
        signal: RunProcessSignal,
        at: chrono::DateTime<chrono::Utc>,
        grace_seconds: u32,
    },
    Finished {
        outcome: RunOutcome,
        reason: String,
        reason_code: Option<RunReasonCode>,
        /// The run process's exit code, when the server ended the run after it exited.
        #[serde(default)]
        exit_code: Option<i64>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct FakeChangeRequest {
    pub(crate) event_id: Uuid,
    pub(crate) run_id: Uuid,
    pub(crate) claim_id: Option<Uuid>,
    pub(crate) change: FakeChange,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct FakeClaim {
    pub(crate) claim_id: Uuid,
    pub(crate) request: FakeRequest,
}

/// A run as listings read it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct FakeRecord {
    pub(crate) run_id: Uuid,
    pub(crate) status: RunStatus,
    #[serde(default)]
    pub(crate) parent_run_id: Option<Uuid>,
    #[serde(default)]
    pub(crate) last_event_storage_id: i64,
    /// The run's frozen request; a row whose request no release reads is listed as unreadable.
    pub(crate) request_json: FakeRequest,
    /// How the server stopped the run process, as listings describe it.
    #[serde(skip)]
    pub(crate) run_process_stop: Option<RunProcessStop>,
    /// The held nodes the run waits for, as listings describe them.
    #[serde(skip)]
    pub(crate) waiting_for: Vec<NodeWait>,
    /// Where a queued run stands and what holds it back, as the queue listing describes it.
    #[serde(skip)]
    pub(crate) queue: Option<dagnet_server::runs::models::RunQueueState>,
    /// The upstream members a group member doesn't wait for, as they stood when it started.
    #[serde(skip)]
    pub(crate) not_waited_for: Vec<dagnet_server::group_outcomes::models::NotWaitedFor>,
}

#[derive(Clone, Debug, Deserialize, serde::Serialize)]
pub(crate) struct FakeNode {
    pub(crate) node_key: String,
    pub(crate) status: String,
    #[serde(default)]
    pub(crate) error_code: Option<String>,
    #[serde(default)]
    pub(crate) skipped_because_of: Option<String>,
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

pub(crate) struct ScopedClaimTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_selected_run: u128,
    pub(crate) expected_unscoped_run: u128,
}

pub(crate) struct PriorityClaimsTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_initial_claims: [u128; 2],
    pub(crate) expected_claim_events: usize,
    pub(crate) expected_failed_runs: usize,
}

pub(crate) struct BacklogClaimTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_independent_run: u128,
}

pub(crate) struct OperatorCancelTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_status: &'static str,
}

pub(crate) struct RunVerdictTestCase {
    pub(crate) description: &'static str,
    pub(crate) run_number: u128,
    pub(crate) nodes: [(&'static str, NodeOutcome, Option<&'static str>); 2],
    pub(crate) expected_outcome: RunOutcome,
    pub(crate) expected_reason: Option<&'static str>,
    pub(crate) expected_refused: RunOutcome,
}

pub(crate) struct AtomicReportsTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_status: &'static str,
}

pub(crate) struct RunProcessStopTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_stop: serde_json::Value,
}

pub(crate) struct UnreadableRunTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_newest: (Vec<u128>, Vec<u128>),
    pub(crate) expected_window_of_two: (Vec<u128>, Vec<u128>),
    pub(crate) expected_queue: (Vec<u128>, Vec<u128>),
    pub(crate) expected_after_marker: Vec<u128>,
    pub(crate) expected_error: &'static str,
}

pub(crate) struct UnreadableQueuedRunTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_queue: (Vec<u128>, Vec<u128>),
    pub(crate) expected_claims: Vec<Option<u128>>,
    pub(crate) expected_status: (&'static str, &'static str),
    pub(crate) expected_reason_code: Option<RunReasonCode>,
}

pub(crate) struct OtherReleaseTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_queue: Vec<u128>,
    pub(crate) expected_claims: Vec<Option<u128>>,
    pub(crate) expected_status: (&'static str, &'static str),
    pub(crate) expected_reason_code: Option<RunReasonCode>,
}

pub(crate) struct UnaddressableQueuedRunTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_claims: Vec<Option<u128>>,
    pub(crate) expected_queued: Vec<&'static str>,
}

pub(crate) struct WaitingForTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) nodes: usize,
    pub(crate) expected_last_node: &'static str,
}

pub(crate) struct WaitEventsTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) holder_location: usize,
    pub(crate) expected_holder: Option<u128>,
}

/// How a run that started `orders` ends: the changes its run process reports, then those the scheduler records under fixed keys.
pub(crate) type LostRunEnding =
    fn(&FakeClaim) -> (Vec<FakeChange>, Vec<(&'static str, FakeChange)>);

pub(crate) struct TakeoverTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) ending: LostRunEnding,
    pub(crate) rebuilt: &'static [&'static str],
    pub(crate) expected_takeover: Option<(&'static str, u32)>,
    pub(crate) expected_error_code: Option<&'static str>,
}

pub(crate) struct GrantedTakeoverTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) ending: LostRunEnding,
    pub(crate) expected_while_held: &'static [&'static str],
    pub(crate) expected_takeover: Option<(&'static str, u32)>,
}

pub(crate) struct ClearsAtTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) warehouse_deadline_in: Option<i64>,
    pub(crate) stale_claim_timeout: &'static str,
    pub(crate) expected_from_deadline: bool,
    pub(crate) expected_seconds_after: i64,
}

pub(crate) struct RefusedConfirmationTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) ending: LostRunEnding,
    pub(crate) rebuilt: &'static [&'static str],
    pub(crate) reason: &'static str,
    pub(crate) expected_refusal: &'static str,
}

pub(crate) struct ConfirmStoppedTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_cleared: &'static [&'static str],
}

pub(crate) struct RunMonitorTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_statuses: [RunStatus; 5],
}

pub(crate) struct MonitorBacklogTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) run_count: usize,
    pub(crate) expected_batches: [usize; 3],
}

pub(crate) struct MonitorTurnTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) stale: (usize, usize),
    pub(crate) expected_marked: (usize, usize),
}

pub(crate) struct ClaimFailureTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_run: u128,
}

pub(crate) struct RunFamilyTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_family: usize,
    pub(crate) expected_carried_under_way: usize,
}

/// A started group run: its location, its run ID, and the claim of its staging member.
pub(crate) struct StartedGroup {
    pub(crate) location_id: Uuid,
    pub(crate) group: Uuid,
    pub(crate) staging: FakeClaim,
}

/// What an ended group run stores of its nodes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct GroupFinishSummary {
    pub(crate) status: String,
    pub(crate) statuses: Vec<(String, String)>,
    pub(crate) counts: BTreeMap<String, i64>,
    /// Whether the group's own node rows are its members'.
    pub(crate) copies_members: bool,
    /// The group's nodes without a stored end or finish.
    pub(crate) unfinished: usize,
    /// The error text and phase of the stored finish of `wide_0001`.
    pub(crate) failure: (Option<String>, Option<String>),
    /// Whether each group node's stored finish is its own node's, and its last change.
    pub(crate) own_events: bool,
}

pub(crate) struct GroupFinishRowsTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) reports: Vec<FakeChange>,
    pub(crate) expected_summary: GroupFinishSummary,
}

pub(crate) struct GroupCancelTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) reports: Vec<FakeChange>,
    pub(crate) expected_summary: GroupFinishSummary,
    pub(crate) expected_member_asked: bool,
}

pub(crate) struct FinishedGroupNodeTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_refusal: &'static str,
    pub(crate) expected_group: &'static str,
    pub(crate) expected_statuses: Vec<(String, String)>,
}

/// One member a test group queues: its job and its nodes.
pub(crate) type GroupMember<'a> = (&'a str, &'a [&'a str]);

pub(crate) struct GroupDependencyTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) dependency_failure: serde_json::Value,
    pub(crate) expected_marts: &'static str,
    pub(crate) expected_inventory: &'static str,
}

pub(crate) struct GroupWarnTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) members: [(&'static str, (NodeOutcome, RunOutcome)); 3],
    pub(crate) expected_group: &'static str,
}

pub(crate) struct GroupOverlapTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_waiting: bool,
    pub(crate) expected_order: Vec<u128>,
    pub(crate) expected_statuses: (&'static str, &'static str),
}

pub(crate) struct MemberRetryTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) staging_nodes: &'static [&'static str],
    pub(crate) retry_outcome: (NodeOutcome, RunOutcome),
    pub(crate) expected_claims: Vec<(String, Option<u8>)>,
    pub(crate) expected_group: &'static str,
}

/// What a person's cancel of a queued group member did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MemberCancelOutcome {
    pub(crate) refusals: Vec<String>,
    /// Whether the cancel, then its replay, was new.
    pub(crate) applied: (bool, bool),
    /// The cancelled member's status and reason.
    pub(crate) cancelled: (String, String),
    pub(crate) ended_refusal: String,
    pub(crate) staging_carried_on: bool,
    /// The group's status and reason once it ended.
    pub(crate) group: (String, String),
}

pub(crate) struct MemberCancelRequestTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_outcome: MemberCancelOutcome,
}

pub(crate) struct MemberRetryScopeTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) scope: dagnet_server::runs::models::RetryMemberScope,
    pub(crate) outcomes: (NodeOutcome, NodeOutcome),
    pub(crate) expected_selection: &'static [&'static str],
}

pub(crate) struct MemberRetryRefusalTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_refusals: [&'static str; 4],
}

/// What a person's retry of a running group member did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct RunningRetryOutcome {
    pub(crate) applied: bool,
    /// The running attempt's status, and whether it was asked to stop.
    pub(crate) stopping: (String, bool),
    /// Whether the next claimed attempt is the person's and reruns the stopped one, its try, and its nodes.
    pub(crate) attempt: (bool, bool, Option<u8>, Vec<String>),
    pub(crate) dependent: String,
    pub(crate) group: String,
}

pub(crate) struct RunningMemberRetryTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) scope: dagnet_server::runs::models::RetryMemberScope,
    pub(crate) expected_selection: &'static [&'static str],
}

/// What a person's retry of a member waiting out its automatic retry's delay did.
#[derive(Debug)]
pub(crate) struct ReplacedRetryOutcome {
    /// Whether the request, then its replay, was new.
    pub(crate) applied: Vec<bool>,
    /// The member's queued attempts: run ID, the attempt each reruns, and its try.
    pub(crate) queued_attempts: Vec<(Uuid, Option<Uuid>, Option<u8>)>,
    /// The one queued attempt expected: the person's, rerunning the automatic retry, as try 2.
    pub(crate) expected_attempts: Vec<(Uuid, Option<Uuid>, Option<u8>)>,
    pub(crate) automatic: String,
    pub(crate) marts_waits_for_the_person: bool,
    /// Whether the person's attempt was claimed next, without a retry delay.
    pub(crate) person_attempt_first: bool,
    pub(crate) group: String,
}

pub(crate) struct ReplacedMemberRetryTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_applied: [bool; 2],
    pub(crate) expected_automatic: &'static str,
    pub(crate) expected_group: &'static str,
}

pub(crate) struct OutlivedRetryGroupTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) retries: usize,
    pub(crate) expected_statuses: (&'static str, &'static str),
}

/// What a job's retry policy did to its failing runs.
#[derive(Debug)]
pub(crate) struct JobRetryOutcome {
    pub(crate) source: Uuid,
    /// Each claimed try: its run ID, the run it reruns, the first run of its chain, and its retry attempt.
    pub(crate) chain: Vec<RetryTry>,
    /// Whether nothing more was claimable once the retries were spent.
    pub(crate) spent: bool,
    /// What holds back each queued run once the delayed job failed.
    pub(crate) delayed_waits: Vec<Vec<String>>,
    /// Whether the delayed retry wasn't claimable before its delay.
    pub(crate) early: bool,
    /// The delayed job's runs' statuses, newest first, once its waiting retry was cancelled.
    pub(crate) inventory: Vec<String>,
}

pub(crate) struct RetryChainTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_attempts: Vec<Option<u8>>,
    pub(crate) expected_delayed_waits: Vec<Vec<String>>,
    pub(crate) expected_inventory: Vec<&'static str>,
}

/// One claimed try of a retried job: its run ID, the run it reruns, the first run of its chain, and its retry attempt.
pub(crate) type RetryTry = (Uuid, Option<Uuid>, Option<Uuid>, Option<u8>);

pub(crate) struct GroupChildLimitTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_claimed_together: usize,
    pub(crate) expected_jobs: Vec<&'static str>,
}

pub(crate) struct NotWaitedForTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_first: Vec<&'static str>,
    pub(crate) expected_not_waited_for: (&'static str, dagnet_server::groups::models::RunStatus),
}

pub(crate) struct CancelledRetryTestCase {
    pub(crate) description: &'static str,
    pub(crate) outcomes: [NodeOutcome; 3],
    pub(crate) run_outcome: RunOutcome,
    pub(crate) cancel_requests: usize,
    pub(crate) expected_retried: Vec<&'static str>,
}

/// A root failure as a test case expects it: its job, its node, and the jobs and nodes it held back.
pub(crate) type ExpectedRootFailure = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

pub(crate) struct GroupRootFailureTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) members: &'static [(&'static str, &'static str, &'static [&'static str])],
    pub(crate) failing: &'static [&'static str],
    pub(crate) expected_root_failures: &'static [ExpectedRootFailure],
}

pub(crate) struct NotBeforeTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) origin: dagnet_server::runs::models::RunOrigin,
    pub(crate) due_minutes_ago: i64,
    pub(crate) not_before_minutes_from_now: i64,
    pub(crate) expected_claimed: Vec<&'static str>,
    /// The hours, from and to, within which staging_job's one `not_before` wait falls due; none when it doesn't wait.
    pub(crate) expected_due_in_hours: Option<(i64, i64)>,
}

pub(crate) struct NotBeforeUpstreamTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) staging: (NodeOutcome, RunOutcome),
    pub(crate) expected_claimed: Vec<&'static str>,
}

pub(crate) struct MixedAdmissionTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) physical_priority: i64,
    pub(crate) parent_priority: i64,
    pub(crate) expected_built: [&'static str; 2],
}

pub(crate) struct ProjectLimitTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) project_limit: u32,
    pub(crate) server_cap: &'static [(&'static str, u32)],
    pub(crate) expected_running_per_location: [usize; 2],
}

pub(crate) struct JobConcurrencyLimitAmountTestCase {
    pub(crate) description: &'static str,
    /// Each run's number, priority, and the job concurrency limits it takes.
    pub(crate) runs: &'static [(
        u128,
        i64,
        &'static [crate::runs::claims_helpers::JobConcurrencyLimitTake<'static>],
    )],
    pub(crate) caps: &'static [(&'static str, u32)],
    pub(crate) expected_claimed: &'static [u128],
    pub(crate) expected_slots: &'static [(&'static str, i64)],
}

pub(crate) struct UnservedGroupTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    /// The statuses of the unserved location's runs, then the served one's: group, then member.
    pub(crate) expected_statuses: [[&'static str; 2]; 2],
}

pub(crate) struct OverlapAllowTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    /// The older group's status, then the newer one's, after the pass that admits groups.
    pub(crate) expected_groups: [&'static str; 2],
    /// Each member claimed, as its group's run number and the node it builds.
    pub(crate) expected_members: [(u128, &'static str); 2],
}

/// What reporting one batch of node results cost, and what it stored.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BatchTurnCost {
    /// The statements of the costliest writer turn applying the batch.
    pub(crate) statements_per_turn: usize,
    /// Whether every change of the batch was new.
    pub(crate) new_on_first: bool,
    /// Whether the run then held every node result reported so far.
    pub(crate) stored: bool,
    /// The changes new when the same batch was sent again.
    pub(crate) new_on_retry: usize,
}

pub(crate) struct BatchTurnCostTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) batches: (usize, usize),
    pub(crate) expected_stored: bool,
    pub(crate) expected_new_on_retry: usize,
    pub(crate) expected_ordered: bool,
}

pub(crate) struct MemberTurnCostTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) members: (usize, usize),
    /// Whether the group's members end by its cancel rather than by its seed failing.
    pub(crate) cancelled: bool,
    pub(crate) expected_every_member_ended: bool,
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
