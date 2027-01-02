use crate::declarations::models::JobConcurrencySlots;
use crate::groups::models::QueueWait;
use crate::groups::models::RunStatus;
use crate::runs::types::RunRequestFields as _;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// A bare run ID requests all its nodes, as before paging.
#[derive(Debug)]
pub struct RunNodesRead(pub Uuid, pub crate::api::models::RunNodesQuery);

impl From<Uuid> for RunNodesRead {
    fn from(id: Uuid) -> Self {
        Self(id, Default::default())
    }
}

/// A run's cancel request: the stored actor, the person's display name when a person asked, and the reason given.
#[derive(Debug)]
pub struct Cancellation {
    pub actor: String,
    pub name: Option<String>,
    pub reason: String,
    /// Whether a person forced the cancel; the actor and reason are then the force's.
    pub forced: bool,
}

/// The cancellation fields of a host's run record.
#[derive(Debug)]
pub struct CancellationFields<'a> {
    pub stopping_until: &'a mut Option<DateTime<Utc>>,
    pub cancelled_by: &'a mut Option<String>,
    pub canceller_name: &'a mut Option<String>,
    pub cancel_reason: &'a mut Option<String>,
    pub cancel_forced: &'a mut bool,
}

impl CancellationFields<'_> {
    /// The stop deadline can change without replacing a previously recorded cancellation.
    pub fn project(self, deadline: Option<DateTime<Utc>>, cancellation: Option<Cancellation>) {
        *self.stopping_until = deadline;
        if let Some(cancel) = cancellation {
            *self.cancelled_by = Some(cancel.actor);
            *self.canceller_name = cancel.name;
            *self.cancel_reason = Some(cancel.reason);
            *self.cancel_forced = cancel.forced;
        }
    }
}

impl Cancellation {
    /// `cancelled by <name, else actor>: <reason>`, `cancelled (forced) by …` once forced.
    pub fn by(&self) -> String {
        format!(
            "cancelled{} by {}: {}",
            if self.forced { " (forced)" } else { "" },
            self.name.as_deref().unwrap_or(&self.actor),
            self.reason
        )
    }
}

/// A node a claimed run waits for and the run holding it, unnamed when that run is in another location or target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct NodeWait {
    pub node_key: String,
    pub run_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<NodeWaitKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_at: Option<DateTime<Utc>>,
    /// The holding run's job, in a run listing; absent for a run of no job, a holder that isn't named, and in the run's log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_key: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NodeWaitKind {
    CapacityBusy,
}

/// Scheduling fields borrowed from a fully decoded host request.
#[derive(Debug)]
pub struct Admission<'a> {
    pub priority: i64,
    pub snapshot_id: Uuid,
    pub group: bool,
    pub run_id: Uuid,
    pub location_id: Uuid,
    pub target: &'a str,
    pub parent_run_id: Option<Uuid>,
    /// Reruns are not subject to the single active job check.
    pub exclusive_job: Option<&'a str>,
    pub job_concurrency_limits: &'a BTreeMap<String, JobConcurrencySlots>,
    pub write_set: &'a BTreeSet<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct QueueCandidate<R> {
    pub request_json: R,
    pub queued_at: DateTime<Utc>,
}

/// A queued top-level run and the limits it takes when admitted, in queue order.
#[derive(Debug)]
pub struct LimitWaiter {
    pub rank: (std::cmp::Reverse<i64>, DateTime<Utc>, Uuid),
    pub run_id: Uuid,
    pub limits: BTreeSet<String>,
}

impl<R: crate::runs::types::AdmissionRequest> QueueCandidate<R> {
    pub fn rank(&self) -> (Reverse<i64>, chrono::DateTime<chrono::Utc>, Uuid) {
        (
            Reverse(self.request_json.admission().priority),
            self.queued_at,
            self.request_json.admission().run_id,
        )
    }
}
impl LimitWaiter {
    /// The first of `limits` the waiter shares when it ranks ahead of the candidate.
    pub(crate) fn ahead_on<'a>(
        &self,
        position: (Reverse<i64>, DateTime<Utc>, Uuid),
        limits: &'a BTreeSet<String>,
    ) -> Option<&'a String> {
        if self.run_id == position.2 || self.rank >= position {
            return None;
        }
        limits.iter().find(|limit| self.limits.contains(*limit))
    }
}

/// Constructed after authentication; this authority is never deserialized from a request body.
#[derive(Clone, Copy, Debug)]
pub enum RunAuthority<'a> {
    Scheduler(&'a dagnet_control::scheduler::models::SchedulerLease),
    RunProcess { run_id: Uuid, claim_id: Uuid },
    Operator(&'a dagnet_auth::credentials::models::AuditContext),
}

#[derive(Clone, Debug, Deserialize)]
pub struct ChangingRun {
    pub status: RunStatus,
    #[serde(rename = "worker_instance")]
    pub run_process_instance: Option<Uuid>,
    pub cancel_requested_at: Option<DateTime<Utc>>,
    pub node_counts_json: BTreeMap<String, i64>,
    /// When the run's newest event was stamped; the next change is stamped after it.
    pub last_stamped_at: Option<DateTime<Utc>>,
}

/// The admission rule of a host event, separate from the host's serialized payload.
#[derive(Debug, Clone, Copy)]
pub enum Transition<'a> {
    LaunchFailed,
    Invalid,
    Claimed,
    Starting,
    Progress,
    RunProcessLost(Uuid),
    Unresponsive,
    Recovered,
    Cancel { forced: bool, reason: &'a str },
    Finish { requires_run_process: bool },
}
#[derive(Debug)]
pub struct RunEvent<'a> {
    pub run_id: Uuid,
    pub event_id: Uuid,
    pub claim_id: Option<Uuid>,
    pub transition: Transition<'a>,
}

/// Terminal outcomes cannot be confused with a request to change an active status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RunOutcome {
    Success,
    Warn,
    Failed,
    Cancelled,
    /// Only a group sets it, on a member it did not run because a job the member depends on failed.
    Skipped,
    /// Only the server sets it, on a member that ran, failed nothing of its own, and skipped nodes because another member's nodes did not succeed.
    Blocked,
}

impl RunOutcome {
    #[must_use]
    pub const fn succeeded(self) -> bool {
        matches!(self, Self::Success | Self::Warn)
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Warn => "warn",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Skipped => "skipped",
            Self::Blocked => "blocked",
        }
    }
}

/// Fields for the durable state projection, whether replaying or applying a new fact.
#[derive(Debug)]
pub enum Projection<'a> {
    Planned,
    Log {
        node_key: &'a str,
        level: &'a str,
        message: &'a str,
    },
    Progress {
        node_key: &'a str,
        rows_so_far: i64,
    },
    Launched,
    Started,
    Unresponsive,
    Recovered,
    CancelRequested,
    RunProcessLost {
        external: &'a str,
        lost: &'a str,
    },
    Finished {
        outcome: RunOutcome,
        reason: &'a str,
        check_blocked: bool,
    },
}

/// A run row the store holds but can't read, such as one whose stored request no longer decodes. Listings name it here rather than leave it out or fail whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct UnreadableRun {
    pub run_id: Uuid,
    /// When it was queued; a page counts it with its runs when it pages on.
    pub queued_at: DateTime<Utc>,
    /// Why the row couldn't be read.
    pub error: String,
}

/// A run and the runs its page shows beside it (its group run, member runs, the run it reruns and its reruns), changed since a version.
#[derive(Debug, Deserialize, Serialize, utoipa::ToSchema)]
pub struct FamilyPage<R> {
    /// The version this answer brings the page to: the newest storage ID of an event of any of these runs. Pass it as `since` on the next read.
    pub version: i64,
    /// Whether `runs` holds every run of the family: the answer to a read without `since`, or with one newer than `version`.
    pub full: bool,
    /// Every run of the family, newest first; a run the page holds that is not here is gone.
    pub run_ids: Vec<Uuid>,
    /// Newest first: every run in a full answer, otherwise each run whose version moved past `since`.
    pub runs: Vec<R>,
}

/// Host-specific request content together with its common queue fields.
#[derive(Debug)]
pub struct QueuedRun<'a> {
    pub admission: Admission<'a>,
    pub image_id: Option<&'a str>,
    pub kind: &'static str,
    pub origin: &'static str,
    pub job_key: Option<&'a str>,
    pub root_run_id: Uuid,
    pub trigger_id: Option<Uuid>,
    pub tick_id: Option<Uuid>,
    pub rerun_of_run_id: Option<Uuid>,
    pub requested_by: &'a str,
    pub selection: &'a BTreeSet<String>,
    pub pending: usize,
    pub stored: serde_json::Value,
}

/// A retry derives its execution scope from a terminal run, never from caller selectors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RerunRequest {
    /// A new random (UUID v4) or time-ordered (UUID v7) ID; name-based (v5) IDs are refused as the server derives those.
    pub run_id: Uuid,
    pub source_run_id: Uuid,
    pub from_failure: bool,
    pub reason: String,
    pub priority: i64,
    /// Rerun only these nodes of the source run; each must be in its selection.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<String>,
}

/// An input a group member read that an earlier member of its group run built on an older version, and whose content has changed since.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StaleRead {
    pub node_key: String,
    /// The version the member that built it ran.
    pub built_on_generation: i64,
    /// The first published version after that one in which the node's content differs; never later than the reading member's own version.
    pub changed_in_generation: i64,
    pub built_by_run_id: Uuid,
}

/// A published version a member of a group run passed over as it started, because that version can't serve it; the member ran the newest version that could.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(deny_unknown_fields)]
pub struct SkippedVersion {
    pub generation: i64,
    /// Why: `group_removed`, `member_removed`, `group_changed`, `selection_removed`, `access_denied`, `database_file_changed` or `unreadable`; runs recorded before access was checked again also show `writes_more` and `rewrites_history`.
    pub reason_code: String,
    /// The reason as one plain sentence, such as `removes support_job from the group`.
    pub message: String,
    /// The member job that passed over the version.
    #[serde(default)]
    pub job_key: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    Job,
    /// Stored runs and events written before the rename say `group`, which still reads.
    #[serde(rename = "job_group", alias = "group")]
    JobGroup,
    Adhoc,
}

impl RunKind {
    /// The value the control store's `kind` column holds; a job group's is `group`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Job => "job",
            Self::JobGroup => "group",
            Self::Adhoc => "adhoc",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RunOrigin {
    Manual,
    Schedule,
    Sensor,
    Rerun,
    Backfill,
}

impl RunOrigin {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Schedule => "schedule",
            Self::Sensor => "sensor",
            Self::Rerun => "rerun",
            Self::Backfill => "backfill",
        }
    }
}

/// Which retry of the job's `[retry]` policy a run is, and when it may start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RunRetry {
    pub attempt: u8,
    pub not_before: DateTime<Utc>,
}

/// A queued run's place in claim order within its location and target, and what holds it back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RunQueueState {
    /// 1-based, in the order the scheduler claims: priority, then queue time.
    pub position: u32,
    /// Empty when nothing holds the run back and it starts on a free run process.
    pub waits: Vec<QueueWait>,
}

/// The level of a line a node logged with `ctx.log`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NodeLogLevel {
    Info,
    Warning,
    Error,
}

impl NodeLogLevel {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NodeOutcome {
    Success,
    Warn,
    Failed,
    Skipped,
    Cancelled,
    /// The run stopped before it reached the node: nothing upstream failed or skipped it.
    NotRun,
}

impl NodeOutcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Warn => "warn",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
            Self::Cancelled => "cancelled",
            Self::NotRun => "not_run",
        }
    }
}

/// One lineage edge between two nodes of a run: `from` is a node that `to` reads, in the snapshot the run was pinned to.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
pub struct RunEdgeRecord {
    pub from: String,
    pub to: String,
}

/// Why a run ended without succeeding, from a closed set; a failed run always has one, except from a run process of a release before codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RunReasonCode {
    /// A node the run built failed.
    NodeFailed,
    /// The command failed outside any node, such as while loading, compiling or planning.
    CommandFailed,
    /// The run process refused the run before building anything, such as for a write outside its frozen set, a missing secret or a project that differs from its snapshot.
    RunRefused,
    /// The run process couldn't start the run, such as when it couldn't read its execution.
    #[serde(alias = "worker_start_failed")]
    RunProcessStartFailed,
    /// The run process lost its control server or its claim while running.
    ControlLost,
    /// The server refused the run process's reports, so the run's record stops at the refusal.
    ReportsRefused,
    /// The run process stopped or vanished without reporting an outcome.
    #[serde(alias = "worker_lost")]
    RunProcessLost,
    /// The supervisor deliberately stopped the run process without a result.
    SupervisorStopped,
    /// The sandbox worker refused the run process configuration, such as an image it can't run.
    LaunchRejected,
    /// The sandbox worker couldn't start the run process.
    LaunchFailed,
    /// The sandbox worker's container API didn't answer on any launch attempt, so the run process never started.
    #[serde(alias = "launcher_unavailable")]
    SandboxWorkerUnavailable,
    /// The snapshot the run pinned can't be read.
    SnapshotUnreadable,
    /// The run's own stored record can't be read.
    RunRecordUnreadable,
    /// A member of the group run failed.
    MemberFailed,
    /// A member didn't run because a member it depends on didn't succeed.
    UpstreamNotSucceeded,
    /// A person, service account or the server cancelled the run.
    Cancelled,
    /// The run's snapshot came from a different SQLBuild release than the server's, so no run process of the server's release may run it.
    ReleaseMismatch,
    /// A code from a newer release than this one.
    #[serde(other)]
    Other,
}

/// A node a claimed run waits for, and the run holding it when that run shares its location and target.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct WaitingNode {
    pub(crate) run_id: Uuid,
    pub(crate) node_key: String,
    pub(crate) holder: Option<Uuid>,
    pub(crate) holder_job: Option<String>,
    pub(crate) requested_at: Option<DateTime<Utc>>,
}

/// A running run's hold on a concurrency slot; the run is named only when it belongs to the listed target.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct QueueHolder {
    pub(crate) held: String,
    pub(crate) run_id: Option<Uuid>,
}

/// A run of a job that holds the job while it runs.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RunningJob {
    pub(crate) run_id: Uuid,
    pub(crate) job_key: String,
}

/// Fairness covers runnable sandbox worker scopes, not queues the installation cannot dispatch.
#[derive(Clone, Copy, Debug)]
pub struct RunDispatch<'a> {
    pub scope: Option<(Uuid, &'a str)>,
    pub eligible: Option<&'a BTreeSet<(Uuid, String)>>,
}

impl<'a> From<Option<(Uuid, &'a str)>> for RunDispatch<'a> {
    fn from(scope: Option<(Uuid, &'a str)>) -> Self {
        Self {
            scope,
            eligible: None,
        }
    }
}

impl<'a> From<(Uuid, &'a str)> for RunDispatch<'a> {
    fn from(scope: (Uuid, &'a str)) -> Self {
        Some(scope).into()
    }
}

/// How the server stopped a run process: when it asked it to stop, the grace it gave, when it killed it, and the exit code it ended the run with.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RunProcessStop {
    /// The newest SIGTERM; null when the server only killed the run process.
    pub sigterm_at: Option<DateTime<Utc>>,
    /// How long the server waits after SIGTERM before SIGKILL, at least; a Python step stopping can extend it up to the server's `max_cancel_grace`.
    pub grace_seconds: u32,
    pub sigkill_at: Option<DateTime<Utc>>,
    /// The run process's exit code when the server ended the run after it exited; null when the run process reported the end itself.
    pub exit_code: Option<i64>,
}

/// One node's finishing fact as the run core reads it.
#[derive(Clone, Copy, Debug)]
pub struct FinishedNodeView<'a> {
    pub node_key: &'a str,
    pub outcome: NodeOutcome,
    pub rows_affected: Option<i64>,
    pub table_rows: Option<i64>,
    pub no_change_reason: Option<&'a str>,
    pub error_code: Option<&'a str>,
    pub skipped_because_of: Option<&'a str>,
    /// What the host did to the node, as the run's node row records it.
    pub action: Option<&'static str>,
    pub warning_count: usize,
    pub soft_skip: bool,
}

/// A run change as the run core reads it: the host's change by reference, with the reports only the host reads folded into `Report`.
#[derive(Clone, Copy, Debug)]
pub enum ChangeView<'a> {
    Launched {
        container_id: Option<&'a str>,
    },
    LaunchFailed {
        code: &'a str,
    },
    LaunchRetrying,
    LaunchInterrupted,
    Started,
    NodeStarted {
        node_key: &'a str,
    },
    NodeProgress {
        node_key: &'a str,
        rows_so_far: i64,
    },
    NodeLog {
        node_key: &'a str,
        level: NodeLogLevel,
        message: &'a str,
    },
    NodeStopping {
        node_key: &'a str,
        grace_seconds: u32,
    },
    NodeFinished(FinishedNodeView<'a>),
    NodesHeldBack,
    CheckStarted {
        node_key: &'a str,
    },
    CheckFinished {
        node_key: &'a str,
        outcome: NodeOutcome,
    },
    Compiled,
    Planned {
        node_keys: &'a BTreeSet<String>,
    },
    Unresponsive,
    Recovered,
    CancelRequested {
        actor: &'a str,
        reason: &'a str,
    },
    ForceCancelRequested {
        actor: &'a str,
        reason: &'a str,
    },
    RunProcessLost {
        run_process_id: uuid::Uuid,
    },
    RunProcessSignalled {
        signal: crate::run_process::models::RunProcessSignal,
        at: chrono::DateTime<chrono::Utc>,
        grace_seconds: u32,
    },
    Finished {
        outcome: crate::runs::models::RunOutcome,
        reason: &'a str,
        reason_code: Option<RunReasonCode>,
        exit_code: Option<i64>,
        /// What the run process suggests doing about the failure, when it sent any.
        help: Option<&'a str>,
    },
    ClaimsReleased {
        node_keys: &'a BTreeSet<String>,
    },
    AuditFailuresIgnored {
        count: u32,
    },
    StatementsConfirmedStopped {
        node_keys: &'a BTreeSet<String>,
    },
    LostRunBlockCleared,
    /// The warehouse user the run process connected as.
    WarehouseUser {
        user: &'a str,
    },
    /// How many statements the run sent without its run tag.
    UntaggedStatements {
        count: u32,
    },
    /// When the warehouse itself stops every statement the run sends.
    WarehouseDeadline {
        at: chrono::DateTime<chrono::Utc>,
    },
    /// A report only the host reads, such as its warehouse user or deliveries; the run core records it and projects nothing.
    Report,
}

/// How the plan a run reports before any of its nodes starts may change them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlannedNodes {
    /// The run reports no plan.
    Fixed,
    /// The plan only removes nodes.
    Narrowed,
    /// The plan replaces the nodes and may add ones the run lacks.
    Replaced,
}

/// A run the scheduler ended because its run process stopped or was stopped without reporting, so its warehouse statements may still be writing `node_keys`, the latest run to start each of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Takeover {
    pub run_id: Uuid,
    pub node_keys: BTreeSet<String>,
    /// The warehouse user its run process connected as, when it reported one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warehouse_user: Option<String>,
    /// How many statements it sent without its run tag, which no warehouse search can find.
    #[serde(default)]
    pub untagged_statements: u32,
    /// When the nodes stop being blocked if its statements can't be confirmed stopped: its warehouse deadline plus a margin where the warehouse enforced one, else `stale_claim_timeout` after the scheduler ended it.
    pub clears_at: DateTime<Utc>,
}

/// Virtual parents and physical children use the same lifecycle evidence during group progress.
#[derive(Debug, serde::Deserialize)]
pub struct JobGroupRun<R> {
    pub request_json: R,
    pub queued_at: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    pub ignored_audit_failures: i64,
    #[serde(flatten)]
    pub state: crate::runs::models::ChangingRun,
}

/// A group member whose stored request no longer decodes, as its own columns say: it counts with the group's other members by its job and status, and runs, retries and admits nothing.
#[derive(Debug, serde::Deserialize)]
pub struct UnreadableMember {
    pub run_id: uuid::Uuid,
    pub job_key: String,
    #[serde(default)]
    pub ignored_audit_failures: i64,
    #[serde(flatten)]
    pub state: crate::runs::models::ChangingRun,
}

#[derive(Debug)]
pub struct JobGroupContext<H: crate::runs::types::RunHost> {
    pub parent: JobGroupRun<H::Request>,
    /// The members whose stored request decodes.
    pub children: Vec<JobGroupRun<H::Request>>,
    /// The members whose stored request doesn't.
    pub unreadable: Vec<UnreadableMember>,
    pub definitions: H::Definitions,
    /// When a schedule or sensor had the group run start, which members' `start_by` counts from; `None` when a person started it or no member has one.
    pub started_for: Option<chrono::DateTime<chrono::Utc>>,
    /// The member attempts in the group run that a person started, which ignore `start_by`: a person's retry, and any automatic retry of one; read only when `started_for` is set.
    pub started_by_person: BTreeSet<uuid::Uuid>,
}

impl<H: crate::runs::types::RunHost> JobGroupContext<H> {
    /// The group the run runs, declared or ad hoc.
    pub fn declaration(&self) -> Option<&crate::groups::models::JobGroupDefinition<H::Job>> {
        H::group_declaration(&self.parent.request_json, &self.definitions)
    }

    /// Every member, readable or not, for the rules that read only its job and status: what a member waits for, what held it back, and how the group ends.
    pub fn members(
        &self,
    ) -> impl Iterator<Item = crate::groups::models::JobGroupMember<'_>> + Clone {
        let readable = self.children.iter().filter_map(|child| {
            Some(crate::groups::models::JobGroupMember {
                run_id: child.request_json.run_id(),
                job_key: child.request_json.job_key()?,
                status: child.state.status,
                attempt: child.request_json.member_attempt(),
            })
        });
        let unreadable =
            self.unreadable
                .iter()
                .map(|member| crate::groups::models::JobGroupMember {
                    run_id: member.run_id,
                    job_key: &member.job_key,
                    status: member.state.status,
                    attempt: None,
                });
        readable.chain(unreadable)
    }

    /// Why a person can't retry or cancel `job` in this group run: it isn't a member, or its stored record can't be read.
    pub(crate) fn no_member(&self, job: &str) -> dagnet_store::store::errors::ControlError {
        let message = if self.unreadable.iter().any(|member| member.job_key == job) {
            format!(
                "{job}'s stored run record can't be read, so this job group run can't retry or cancel it; start a new run instead"
            )
        } else {
            format!("{job} is not a member of this job group run")
        };
        dagnet_store::store::errors::ControlError::Invalid(message)
    }
}

/// A node's end the run core decided on.
#[derive(Clone, Debug)]
pub struct NodeEnd {
    pub node_key: String,
    pub outcome: NodeOutcome,
    pub rows_affected: Option<i64>,
    pub table_rows: Option<i64>,
    pub no_change_reason: Option<String>,
    pub error_code: Option<String>,
    pub skipped_because_of: Option<String>,
    pub error_message: Option<String>,
    pub phase: Option<String>,
}

/// Whether a published version can serve a group member as it starts.
pub enum VersionFit<R> {
    /// The version is the one the member already runs.
    Own,
    /// The member frozen again from the version.
    Serves(Box<R>),
    /// It can't, with a reason code and the reason as one plain sentence.
    Skipped(&'static str, String),
}

/// Whether a failed run's retry was queued, and whether it stays inside a group run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueuedRetry {
    None,
    Run,
    Member,
}

/// A person's retry of a member job inside its group run, which is still going: the member's next attempt there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RetryMemberRequest {
    /// A new random (UUID v4) or time-ordered (UUID v7) ID; name-based (v5) IDs are refused as the server derives those.
    pub run_id: Uuid,
    pub job_group_run_id: Uuid,
    pub job_key: String,
    pub scope: RetryMemberScope,
    pub reason: String,
}

/// What a person's member retry builds again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RetryMemberScope {
    /// The member's failed, cancelled and unreached nodes, with those it skipped because of them.
    UnfinishedNodes,
    /// Every node the member selects in the group run.
    WholeJob,
}

/// Browser cancellation cannot supply an actor, claim or lifecycle transition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelRunRequest {
    pub run_id: Uuid,
    pub event_id: Uuid,
    pub reason: String,
    /// Kill the run process now instead of waiting for it to stop; only while the run is already being cancelled.
    #[serde(default)]
    pub force: bool,
}

/// A person's cancel of a member job inside its group run, while the member is still queued or running.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelMemberRequest {
    pub event_id: Uuid,
    pub job_group_run_id: Uuid,
    pub job_key: String,
    pub reason: String,
    /// Kill the member's run process now instead of waiting for it to stop; only while the member is already being cancelled.
    #[serde(default)]
    pub force: bool,
}

/// What a person asks to do to a run, which the host authorizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunAction {
    /// Run its nodes again.
    Rerun,
    /// Stop it.
    Cancel,
}

/// Facts from before the host added any required dependencies.
#[derive(Debug)]
#[must_use]
pub struct RerunSelection {
    pub(crate) from_failure: bool,
    pub(crate) missing_named: bool,
}

impl RerunSelection {
    /// Check after authorizing the resulting execution, including its writes.
    pub fn validate(
        self,
        terminal_or_retry: bool,
        empty: bool,
    ) -> Result<(), dagnet_store::store::errors::ControlError> {
        use dagnet_store::store::errors::ControlError;
        if !terminal_or_retry {
            return Err(ControlError::Invalid(
                "rerun requires a terminal source run".into(),
            ));
        }
        if self.from_failure && empty {
            return Err(ControlError::Invalid(
                "source run has no failed, cancelled, skipped or unreached nodes".into(),
            ));
        }
        if self.missing_named {
            return Err(ControlError::Invalid(
                "rerun nodes must be in the source run's selection".into(),
            ));
        }
        Ok(())
    }
}

/// A finished run process invocation the server still holds, for its location to copy into the target's own Recall store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RecallDeliveryInvocation {
    pub invocation_id: String,
    /// RFC 3339, as the invocation's rows carry it.
    pub invocation_started_at: String,
    pub run_id: uuid::Uuid,
    pub run_ended_at: chrono::DateTime<chrono::Utc>,
}

/// The last finished run one page of a Recall delivery listing named, and when the listing's first page was read, which fixes its windows; the next page starts after that run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RecallDeliveryRunCursor {
    pub ended_at: chrono::DateTime<chrono::Utc>,
    pub run_id: uuid::Uuid,
    pub listed_at: chrono::DateTime<chrono::Utc>,
}

/// The finished runs of a target one Recall delivery listing reads: those that ended at or after `since` and, with the server's `run_log_days`, only within the rolling windows; after `after` when continuing, at most `limit` runs.
#[derive(Clone, Copy, Debug)]
pub struct RecallDeliveryWindow {
    pub since: chrono::DateTime<chrono::Utc>,
    pub after: Option<RecallDeliveryRunCursor>,
    pub limit: Option<usize>,
    pub run_log_days: Option<u16>,
}

/// One page of the run process invocations and scheduler decisions of a target's finished runs, oldest run first, and the run the next page starts after; `next` is absent on the last page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RecallDeliveryRunsPage {
    pub invocations: Vec<RecallDeliveryInvocation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<RecallDeliveryRunCursor>,
    /// The server's `run_log_days` the windows came from, which the location's delivery report carries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_log_days: Option<u16>,
}

/// What a run process's heartbeat learns: whether to stop, and which nodes other runs still hold.
#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct HeartbeatResponse {
    pub cancel_requested: bool,
    /// The run writes each of these once a later heartbeat no longer lists it.
    #[serde(default)]
    pub waiting_nodes: BTreeSet<String>,
    /// Ended runs whose statements may still write nodes another run handed this one, which it hasn't started; it stops each before writing them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takeovers: Vec<Takeover>,
}

/// What storing one run event did, as the run core settles it.
#[derive(Clone, Copy, Debug)]
pub struct AppendedEvent {
    /// The store held the event and this one is new.
    pub inserted: bool,
    pub storage_id: Option<i64>,
    /// The store already held a different fact under the event's ID.
    pub conflicting: bool,
}

/// The list's structured search. Values within a field are alternatives, fields narrow each other.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct RunFilter {
    pub kinds: Vec<RunKind>,
    pub origins: Vec<String>,
    pub statuses: Vec<String>,
    pub job_keys: Vec<String>,
    pub snapshot_names: Vec<String>,
    pub schedules: Vec<String>,
    pub sensors: Vec<String>,
    pub node_keys: Vec<String>,
    pub ids: Vec<String>,
    pub requested_by: Vec<String>,
    pub text: String,
}

/// The visible prefix of a listing. Its first row stays anchored at the newest match.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RunView {
    pub(crate) query: RunRowQuery,
    pub(crate) hours: Option<u16>,
    #[serde(default)]
    pub(crate) expanded: BTreeSet<Uuid>,
}

/// A page in the same order as the newest-first listing, including the filters used for its tab counts.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct RunRowQuery {
    pub tab: Option<String>,
    #[serde(default)]
    pub filter: RunFilter,
    pub since: Option<DateTime<Utc>>,
    pub until: Option<DateTime<Utc>>,
    #[serde(default)]
    pub include_children: bool,
    pub parent_run_id: Option<Uuid>,
    pub cursor: Option<String>,
    pub limit: Option<u32>,
}

/// Only the columns needed to select a page, without any frozen requests or event history.
#[derive(Debug, Deserialize)]
pub(crate) struct RunSummary {
    pub run_id: Uuid,
    pub parent_run_id: Option<Uuid>,
    pub queued_at: DateTime<Utc>,
    /// The stored spelling, so the full record decoder can mark an unknown kind unreadable without losing the page.
    pub kind: String,
    pub origin: String,
    pub status: String,
    pub job_key: Option<String>,
    pub snapshot_name: Option<String>,
    pub trigger_name: Option<String>,
    pub requested_by: String,
    pub requester_name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, utoipa::ToSchema)]
pub(crate) struct RunTabCounts {
    pub active: usize,
    pub queued: usize,
    /// The unfiltered queue view, capped at the same 1000 entries as the queue listing.
    pub queue: u64,
}

/// Values that can change without a run notification, including when retention removes a member.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct RunPageStamp {
    pub run_id: Uuid,
    pub last_heartbeat_at: Option<DateTime<Utc>>,
    pub children: usize,
}

/// Filtered runs with counts from before the tab filter and children from before any row filter.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub(crate) struct RunPage<R> {
    #[serde(skip)]
    pub stamps: Vec<RunPageStamp>,
    pub runs: Vec<R>,
    pub unreadable: Vec<UnreadableRun>,
    pub children: BTreeMap<Uuid, usize>,
    pub counts: RunTabCounts,
    pub next_cursor: Option<String>,
}

/// A listing of runs: those it read, and a marker for each row in the same window it couldn't read.
#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RunListing<R> {
    /// Newest first, or the queue in claim order.
    pub runs: Vec<R>,
    /// Rows of the same window that couldn't be read, in the same order; together with `runs` they hold at most the listing's limit.
    pub unreadable: Vec<UnreadableRun>,
}

/// A run's and its member runs' nodes changed since a version, by run, oldest run first.
#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RunNodeChanges<N> {
    /// The version this answer brings the page to: the newest storage ID of an event that changed these runs' nodes. Pass it as `since` on the next read.
    pub version: i64,
    /// Whether this is every node of every run, which replaces all the page holds.
    pub full: bool,
    /// Parent and member count on paged reads. Restart if this or `version` changes: retention can remove a member without a new event.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family_size: Option<usize>,
    /// Every run in a full answer; otherwise only the runs with changes.
    pub runs: Vec<N>,
}

/// One build attempt of a node by a run in this target; the same metadata as the run's node list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct NodeRunRecord {
    pub run_id: Uuid,
    pub job_key: Option<String>,
    pub queued_at: DateTime<Utc>,
    pub status: String,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub rows_affected: Option<i64>,
    /// Rows in a table the build rebuilt, counted after it; None for other builds.
    pub table_rows: Option<i64>,
    pub error_code: Option<String>,
    pub skipped_because_of: Option<String>,
}

/// One node of one run whose error to read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RunNodeErrorKey {
    pub run_id: Uuid,
    pub node_key: String,
}

/// Up to 100 nodes whose errors to read, from any runs of the location target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RunNodeErrorsRequest {
    pub nodes: Vec<RunNodeErrorKey>,
}

/// A failed node's error, as a person with view.evidence on it reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RunNodeFailure {
    pub node_key: String,
    pub error_code: Option<String>,
    /// Null when the run process reported none or the run's history has been pruned.
    pub message: Option<String>,
    /// Relative to the project root, with `/` separators; null when the run's snapshot is gone.
    pub path: Option<String>,
    /// Where the node failed, such as `staging`, `audit` or `post_hook`; null for other nodes or when not reported.
    pub phase: Option<String>,
    /// What the node warned of while it ran; absent when there are none or the run's history has been pruned.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// The node in the run's UI page; null when the server has no origin.
    pub url: Option<String>,
    /// The node's output in the UI; null when the server has no origin.
    pub logs_url: Option<String>,
}

/// One node's error read: its failure, its refusal, or neither when the node is not in that run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RunNodeErrorRead {
    pub run_id: Uuid,
    pub node_key: String,
    /// Null when refused or when the node is not in that run.
    pub error: Option<RunNodeFailure>,
    /// Why the person may not read this node's error; null when they may.
    pub refusal: Option<String>,
    /// The audited decision behind a refusal; null when allowed.
    pub decision_id: Option<Uuid>,
}

/// A selection to evaluate, as typed: `select` and `exclude` each hold space-separated selectors, as `build -s … --exclude …` takes them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectionQuery {
    #[serde(default)]
    pub select: String,
    #[serde(default)]
    pub exclude: String,
    /// How many sorted keys to skip.
    pub offset: Option<u32>,
    /// Page size; defaults to 1,000, clamped to 1..10,000.
    pub limit: Option<u32>,
}

/// The nodes a selection picks in the current publication, or why the host refuses the selectors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SelectionEvaluation {
    /// The publication evaluated; `None` before the first one.
    pub snapshot_id: Option<Uuid>,
    /// Every selected node and audit, across all pages.
    pub count: u64,
    /// How many of them are audits, for a host that has them.
    #[serde(default)]
    pub audits: u64,
    /// One page of the selected `kind:name` keys, sorted.
    pub keys: Vec<String>,
    /// The offset of the next page, when there is one.
    pub next_offset: Option<u32>,
    pub error: Option<SelectionProblem>,
}

/// Why the host refuses a selection, where, and what might have been meant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SelectionProblem {
    /// The selector error code, such as `S007`; `None` when the selection as a whole is refused.
    pub code: Option<String>,
    pub message: String,
    /// The host's own help line, such as "did you mean 'orders'?".
    pub help: Option<String>,
    /// The selector token the error comes from, when one token causes it.
    pub location: Option<SelectionLocation>,
    /// Replacements for that whole token, closest first.
    pub suggestions: Vec<String>,
    /// The comma part of that token the host refused, when it names one selector value.
    pub refused: Option<SelectionRefusal>,
}

/// One refused comma part: its exact text and position in the token, its selector type and value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SelectionRefusal {
    /// The part as typed, such as `+tag:finanse`.
    pub part: String,
    /// Which comma part of the token it is, from 0.
    pub index: u32,
    /// The selector type, such as `tag`, `name`, or a node type such as `asset`.
    #[serde(rename = "type")]
    pub selector_type: String,
    /// The value the part names, without its type prefix or `+` markers, such as `finanse`.
    pub value: String,
}

/// One selector token in the request's `select` or `exclude` text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SelectionLocation {
    pub field: SelectionField,
    pub token: String,
    /// Where the token starts and ends in its field, in UTF-16 code units, as JavaScript indexes strings.
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SelectionField {
    Select,
    Exclude,
}

/// One selector value and the number of nodes it selects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct VocabularyEntry {
    pub value: String,
    pub count: u64,
}

/// The past runs to read for a command's run selectors.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PastRunsQuery {
    /// Comma-separated run IDs, full or a unique prefix of at least 8 characters.
    #[serde(default)]
    pub ids: String,
}

/// The past runs read, each by the ID as given, or why one can't be: too short, unknown or ambiguous.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PastRunsRead<R> {
    /// Each run by the ID as given; empty when `error` is set.
    pub runs: BTreeMap<String, R>,
    pub error: Option<String>,
}

/// The project's variables on a target, as a plan offers them after `--vars`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SelectionVariables {
    /// The publication described; `None` before the first one.
    pub snapshot_id: Option<Uuid>,
    /// Python nodes that may read any variable through `ctx.vars`.
    pub any_readers: usize,
    /// By name.
    pub variables: Vec<SelectionVariable>,
}

/// One variable: what declares it, each value set for it, and how many nodes read it by name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SelectionVariable {
    pub name: String,
    /// The project declares it; false for one only a target or job sets, or a node reads.
    pub declared: bool,
    pub description: Option<String>,
    /// The only values it takes, when its declaration lists them; withheld like a value.
    pub allowed: Option<Vec<serde_json::Value>>,
    pub project_default: Option<serde_json::Value>,
    /// Its value on this target, which overrides the project's.
    pub target_value: Option<serde_json::Value>,
    /// The jobs whose settings set it.
    pub jobs: Vec<JobVariableValue>,
    /// Nodes that read it by name.
    pub read_by: usize,
}

/// A job's own value for a variable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct JobVariableValue {
    pub job: String,
    pub value: serde_json::Value,
}
