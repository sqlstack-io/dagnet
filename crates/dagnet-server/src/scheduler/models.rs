use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use dagnet_api::api::errors::ApiError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub(crate) struct StrandedNode {
    pub(crate) location_id: Uuid,
    pub(crate) target: String,
    pub(crate) run_id: Uuid,
    pub(crate) session_id: Uuid,
    pub(crate) node_key: String,
    pub(crate) attempt: i64,
    pub(crate) lease_id: Uuid,
}

/// Only the supervisor that has stopped the entire process tree may confirm a fence.
pub enum LeaseUpdate {
    Renew,
    Finished(crate::runs::models::RunOutcome),
    Fenced,
}

/// What a sensor turned back on does with the events from while it was paused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SensorResume {
    /// Deliver every event from the paused period, in order.
    CatchUp,
    /// Start from now; events from the paused period are never delivered.
    Skip,
}

/// A paused sensor that a change would turn on with missed events and neither a `resume` nor an `on_resume` to say what to do with them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SensorChoiceNeeded {
    pub trigger_id: Uuid,
    pub name: String,
    /// Counted up to 1,000.
    pub events: usize,
    /// Whether counting stopped early, so there may be more; `events` can then be 0.
    pub more: bool,
}

/// Operator changes are immutable facts; clearing an override restores the published code default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TriggerChange {
    /// Turn the trigger on; for a sensor with events from while it was paused, `resume` says what to do with them, overriding its `on_resume`.
    Enable {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resume: Option<SensorResume>,
    },
    Pause,
    /// Restore the published code default; when that turns a paused sensor on, `resume` applies as for `Enable`.
    ResetDefault {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resume: Option<SensorResume>,
    },
    SetCursor {
        time: DateTime<Utc>,
    },
    /// A sensor reads every retained event again from the start.
    ResetCursor,
    /// A sensor's stuck `event` counts as delivered without calling the function again.
    SkipEvent {
        event: String,
    },
}

/// Several trigger changes made together, all or nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TriggerChangeBatch {
    /// Only `enable`, `pause` and `reset_default`, each on its own trigger.
    pub changes: Vec<TriggerChangeRequest>,
}

/// What a batch of trigger changes did: each change applied or already made, in order, or nothing because some sensors need a choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TriggerBatchOutcome {
    Applied(Vec<bool>),
    ChoiceNeeded(Vec<SensorChoiceNeeded>),
}

impl TriggerChange {
    /// What a change that turns a paused sensor on does with its missed events, when the operator chose.
    #[must_use]
    pub const fn resume(&self) -> Option<SensorResume> {
        match self {
            Self::Enable { resume } | Self::ResetDefault { resume } => *resume,
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TriggerChangeRequest {
    pub event_id: uuid::Uuid,
    pub trigger_id: uuid::Uuid,
    pub actor: String,
    pub reason: String,
    pub change: TriggerChange,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct TriggerChangeRecord {
    pub request_json: TriggerChangeRequest,
    pub occurred_at: DateTime<Utc>,
    pub snapshot_id: uuid::Uuid,
}
/// One operator change of a trigger, as a person reads it: what changed, who changed it, when and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PersonTriggerChange {
    /// The change's own ID, as recorded in the security audit.
    pub event_id: uuid::Uuid,
    pub change: TriggerChange,
    /// The audited actor, such as `principal:<id>` for a person.
    pub actor: String,
    /// The person's name when the actor is a person who still exists.
    pub actor_name: Option<String>,
    /// The operator's reason, with credential-shaped text redacted.
    pub reason: String,
    pub occurred_at: DateTime<Utc>,
    /// The publication that was current when the change was made.
    pub snapshot_id: uuid::Uuid,
}

/// Which event a trial calls a sensor with, or `Recent` to list the ones it could.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "choice", rename_all = "snake_case", deny_unknown_fields)]
pub enum SensorEventChoice {
    Recent { limit: u32 },
    Latest,
    Event { event_id: String },
    Run { run_id: Uuid },
}

/// How a trial chooses events: at most one of `latest`, `event` and `run`, else the newest `limit`.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
pub struct SensorEventsQuery {
    limit: Option<u32>,
    latest: Option<bool>,
    event: Option<String>,
    run: Option<Uuid>,
}

impl TryFrom<SensorEventsQuery> for SensorEventChoice {
    type Error = ApiError;
    fn try_from(options: SensorEventsQuery) -> Result<Self, Self::Error> {
        Ok(
            match (options.latest.unwrap_or(false), options.event, options.run) {
                (false, None, None) => SensorEventChoice::Recent {
                    limit: options.limit.unwrap_or(10),
                },
                (true, None, None) => SensorEventChoice::Latest,
                (false, Some(event_id), None) => SensorEventChoice::Event { event_id },
                (false, None, Some(run_id)) => SensorEventChoice::Run { run_id },
                _ => {
                    return Err(ApiError {
                        status: StatusCode::BAD_REQUEST,
                        message: "choose at most one of latest, event and run".into(),
                        decision_id: None,
                        code: None,
                        field: None,
                        cause: None,
                    });
                }
            },
        )
    }
}

impl SensorEventChoice {
    #[must_use]
    pub fn query(&self) -> [(&'static str, String); 1] {
        match self {
            SensorEventChoice::Recent { limit } => [("limit", limit.to_string())],
            SensorEventChoice::Latest => [("latest", "true".to_owned())],
            SensorEventChoice::Event { event_id } => [("event", event_id.clone())],
            SensorEventChoice::Run { run_id } => [("run", run_id.to_string())],
        }
    }
}

/// A live trigger and the snapshot it was published in.
#[derive(Debug, Deserialize)]
pub struct PublishedTrigger {
    pub trigger_id: Uuid,
    pub name: String,
    pub location_id: Uuid,
    pub location_name: String,
    pub target: String,
    pub snapshot_id: Uuid,
}

use dagnet_control::scheduler::models::SchedulerLease;

#[derive(Debug)]
pub struct Binding {
    pub env: Result<BTreeMap<String, String>, String>,
    pub cleanup: Box<dyn super::types::DeviceCleanup>,
}

/// Process identity survives cycles; the database remains authoritative for leadership.
#[derive(Clone, Debug)]
pub struct SchedulerState {
    pub binder: Option<std::sync::Arc<dyn super::types::DeviceBinder>>,
    pub(crate) holder: Uuid,
    pub(crate) lease: Option<SchedulerLease>,
    pub(crate) remote_dispatch: Option<tokio::sync::watch::Sender<Option<SchedulerLease>>>,
    pub(crate) placement_timeout: Option<chrono::TimeDelta>,
    pub(crate) pruned_at: Option<std::time::Instant>,
    /// The address people reach the UI at, which sensor events link runs under.
    pub(crate) origin: Option<String>,
    /// The server's health, which each cycle reports to.
    pub(crate) health: Option<crate::health::models::ServerHealth>,
}

impl SchedulerState {
    #[must_use]
    pub const fn lease(&self) -> Option<&SchedulerLease> {
        self.lease.as_ref()
    }

    #[must_use]
    pub const fn new(holder: Uuid) -> Self {
        Self {
            binder: None,
            holder,
            lease: None,
            remote_dispatch: None,
            placement_timeout: None,
            pruned_at: None,
            origin: None,
            health: None,
        }
    }

    #[must_use]
    pub fn with_remote_dispatch(
        mut self,
        dispatch: tokio::sync::watch::Sender<Option<SchedulerLease>>,
    ) -> Self {
        self.remote_dispatch = Some(dispatch);
        self
    }

    /// The state whose cycles report to the server's `health`.
    #[must_use]
    pub fn with_health(self, health: crate::health::models::ServerHealth) -> Self {
        Self {
            health: Some(health),
            ..self
        }
    }

    /// The state whose sensor events link runs under `origin`, such as `https://example.com`.
    #[must_use]
    pub fn with_origin(self, origin: Option<String>) -> Self {
        Self { origin, ..self }
    }
}

#[derive(Clone, Debug)]
pub struct SchedulerCycle {
    pub leader: bool,
    pub evaluated: usize,
    pub ticks: usize,
    pub unresponsive: usize,
    pub wait_for: std::time::Duration,
    /// When `wait_for` was read, so the loop wakes on time however long the store takes afterwards.
    pub wait_from: std::time::Instant,
    pub timings: CycleTimings,
}

/// Wall time per cycle phase, which separates a late wake from slow store writes.
#[derive(Clone, Debug)]
pub struct CycleTimings {
    pub started_at: DateTime<Utc>,
    pub lease: std::time::Duration,
    pub triggers: std::time::Duration,
    pub monitor: std::time::Duration,
    pub prune: std::time::Duration,
    pub next_due: std::time::Duration,
}

impl CycleTimings {
    pub fn total(&self) -> std::time::Duration {
        self.lease + self.triggers + self.monitor + self.prune + self.next_due
    }
}

/// Which due triggers a scheduler drain evaluates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DueKind {
    Schedule,
    Sensor,
}

impl DueKind {
    /// The `triggers.kind` it reads.
    pub fn stored(self) -> &'static str {
        match self {
            Self::Schedule => "schedule",
            Self::Sensor => "sensor",
        }
    }
}

/// Failures the scheduler has retried in a row: sandbox worker requests, fences of one step, and cycles stopped at the control database's statement limit since the last that completed, with since when and how long such a streak may last before health says the scheduler is failing.
#[derive(Clone, Debug)]
pub struct SchedulerRetries {
    pub sandbox_worker_failures: u32,
    /// The step the latest cycles were fenced in, when a lease check named it.
    pub fenced_step: Option<dagnet_store::store::models::LeaseStep>,
    /// How many cycles in a row ended fenced in `fenced_step`.
    pub fences: u32,
    /// The last cycle ended fenced, so the next one, which finds the lease gone, still belongs to the same run of fences.
    pub rejoining: bool,
    pub timeouts: u32,
    pub timed_out_since: Option<tokio::time::Instant>,
    pub failing_after: std::time::Duration,
}

impl Default for SchedulerRetries {
    fn default() -> Self {
        Self {
            sandbox_worker_failures: 0,
            fenced_step: None,
            fences: 0,
            rejoining: false,
            timeouts: 0,
            timed_out_since: None,
            failing_after: crate::scheduler::constants::TIMED_OUT_FAILING_AFTER,
        }
    }
}

/// The watchdog can renew the dedicated lease, never open a writer transaction.
#[derive(Clone, Debug)]
pub(crate) struct LeaseRenewal(dagnet_store::store::models::ControlStore);
impl From<&dagnet_store::store::models::ControlStore> for LeaseRenewal {
    fn from(store: &dagnet_store::store::models::ControlStore) -> Self {
        Self(store.clone())
    }
}
impl LeaseRenewal {
    pub(crate) async fn renew(
        &self,
        lease: &SchedulerLease,
    ) -> Result<SchedulerLease, dagnet_store::store::errors::ControlError> {
        dagnet_control::scheduler::main::renew_lease::renew_lease(&self.0, lease).await
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TriggerStatus {
    #[default]
    Running,
    Paused,
}

impl TriggerStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Paused => "paused",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct DueTrigger<Definition, Job, Kind> {
    pub trigger_id: Uuid,
    pub location_id: Uuid,
    pub target: String,
    pub job_key: String,
    pub snapshot_id: Uuid,
    pub image_id: Option<String>,
    pub definition_json: Definition,
    pub job_json: Job,
    pub run_kind: Kind,
    pub started_at: DateTime<Utc>,
    pub last_tick_for: Option<DateTime<Utc>>,
    pub status: TriggerStatus,
}

/// The installed asset host of the shared scheduling loop.
#[derive(Debug)]
pub struct AssetScheduler;

#[derive(Debug)]
pub struct AssetRunProcess {
    pub(crate) claim: AssetClaim,
    pub(crate) remote: bool,
    pub(crate) ownership: Option<dagnet_process::ownership::models::RecoveredOwnership>,
    pub(crate) placement: Option<(Uuid, SchedulerState)>,
    pub(crate) replies: Option<tokio::sync::mpsc::UnboundedSender<Vec<u8>>>,
    pub(crate) waiting: std::collections::BTreeSet<String>,
    pub(crate) renewed: std::time::Instant,
    pub(crate) held: BTreeMap<String, dagnet_control::inventory::models::Lease>,
    pub(crate) cleanup: BTreeMap<String, Box<dyn super::types::DeviceCleanup>>,
    pub(crate) binding_failed: std::collections::BTreeSet<String>,
    pub(crate) cleanup_failed: std::collections::BTreeSet<String>,
    pub(crate) report: Option<std::fs::File>,
    pub(crate) output: Option<crate::run_output::models::OutputStore>,
    pub(crate) capture: Option<tokio::task::JoinHandle<Option<String>>>,
    pub(crate) output_warning: Option<String>,
    pub(crate) child: Option<crate::sandbox_workers::models::RunProcessChild>,
    pub(crate) stopping: Option<(std::time::Instant, &'static str)>,
    pub(crate) exit: Option<dagnet_cli::run_processes::models::RunProcessExit>,
    pub(crate) forced: bool,
    pub(crate) killed: bool,
    /// What the run process's report has told so far, read while the run process runs.
    pub(crate) told: ReportProgress,
}

/// How far the server has read a run process's report, and the node starts and finishes it projected from it.
#[derive(Debug, Default)]
pub struct ReportProgress {
    pub(crate) partial: Vec<u8>,
    pub(crate) offered: BTreeMap<String, serde_json::Value>,
    pub(crate) mappings: BTreeMap<String, serde_json::Value>,
    pub(crate) pins: BTreeMap<String, serde_json::Value>,
    /// The bytes read, up to the end of the last whole line.
    pub(crate) read: u64,
    pub(crate) seen: ToldSoFar,
    /// Why the report stopped being read: a line that breaks its rules. The run fails with it.
    pub(crate) broken: Option<&'static str>,
}

/// The nodes a run process's report started and finished, and its preparation steps started and done.
#[derive(Clone, Debug, Default)]
pub struct ToldSoFar {
    pub(crate) claimed_items: std::collections::BTreeSet<String>,
    pub(crate) evidence: std::collections::BTreeSet<(String, String)>,
    pub(crate) requested: std::collections::BTreeSet<String>,
    pub(crate) released: std::collections::BTreeMap<String, crate::runs::models::RunOutcome>,
    pub(crate) started: std::collections::BTreeSet<String>,
    pub(crate) finished: std::collections::BTreeMap<String, crate::runs::models::RunOutcome>,
    pub(crate) steps_started: std::collections::BTreeSet<String>,
    pub(crate) steps_done: std::collections::BTreeSet<String>,
}

/// A person asks `dgn server` to run a published job now; the server resolves the selectors, never the caller.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AssetJobRunRequest {
    /// A new random (UUID v4) or time-ordered (UUID v7) ID; resending it with the same request changes nothing.
    pub run_id: Uuid,
    pub location_id: Uuid,
    pub target: String,
    pub job_key: String,
    pub reason: String,
    pub priority: i64,
    /// Narrow the job with `dgn build` selectors; only nodes already in the job can remain.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub select: Vec<String>,
    /// Leave nodes out of the job with `dgn build` selectors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
    /// Command line values in application order. Only the server resolves amounts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resource_overrides: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_job_settings: bool,
    /// Explicit --reuse, independent of each selected job's settings.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reuse: bool,
    /// The published snapshot to run, at its newest generation; `default` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<String>,
}

/// What a job run request did: the run that builds what it asked for, and whether that run was queued now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct JobRunResponse {
    /// False when the same run ID already queued the same request, or when the request joined a run still waiting on the same named snapshot.
    pub applied: bool,
    /// The request's own run, or the waiting run it joined.
    pub run_id: Uuid,
}

/// The authorized selection and its declared requirements, before queueing.
#[derive(Debug)]
pub(crate) struct RequestedJob {
    pub snapshot_id: Uuid,
    pub kind: crate::runs::models::RunKind,
    pub job: crate::declarations::models::JobDefinition<serde_json::Value>,
    pub selection: std::collections::BTreeSet<String>,
    pub changes: BTreeMap<String, serde_json::Value>,
    pub resources: BTreeMap<String, serde_json::Value>,
}

/// What a job run request would run if it were sent now, without queuing anything.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct JobPlanResponse {
    /// Each selected node's declared inputs and whether this run selects them.
    pub inputs: BTreeMap<String, BTreeMap<String, String>>,
    /// Estimates from published definitions and visible history, never a promise of a cache hit.
    pub reuse: BTreeMap<String, ReuseEstimate>,
    /// The snapshot the run would start on: the newest generation of the requested name.
    pub snapshot_id: Uuid,
    /// That snapshot's generation of its name.
    pub generation: Option<i64>,
    /// The nodes the run would build, in key order.
    pub selection: Vec<String>,
    /// Requests declared by selected assets, keyed by node.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub resources: BTreeMap<String, serde_json::Value>,
    /// Before and after requests and the reasons for applying or skipping each value.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub resource_overrides: BTreeMap<String, serde_json::Value>,
    /// Selected nodes whose requests cannot fit on any one compatible host.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unplaceable: Vec<String>,
    /// Why each unplaceable node cannot run, keyed by node.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unplaceable_reasons: BTreeMap<String, String>,
    /// The run still waiting on the same named snapshot that the same build request would join instead of queuing its own.
    pub joins: Option<Uuid>,
}

/// The evidence available without starting a worker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ReuseEstimate {
    pub outcome: String,
    pub reason: String,
    pub source_run_id: Option<Uuid>,
    pub unknown_until_run: Vec<String>,
}

/// One completed publication of a named snapshot, with its manifest.
#[derive(Debug)]
pub(crate) struct NamedPublication {
    pub(crate) snapshot_id: Uuid,
    pub(crate) generation: i64,
    pub(crate) manifest: serde_json::Value,
}

/// One asset or check of a published snapshot, as a manual run's selectors resolve over it and the node list shows it.
#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AssetNode {
    pub key: String,
    pub check: bool,
    #[serde(skip)]
    pub(crate) cache: bool,
    #[serde(skip)]
    pub(crate) runtime_producer: Option<String>,
    #[serde(skip)]
    pub(crate) resources: Option<serde_json::Value>,
    /// Its upstream node keys.
    pub depends_on: Vec<String>,
    pub tags: Vec<String>,
    /// The project file that declares it, relative to the project root.
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// The columns its declaration names; empty when it names none, or names them in a shape this release can't read.
    #[serde(default)]
    pub columns: Vec<DeclaredColumn>,
    /// Each declared column's upstream columns, as the declaration states them; not derived from its code.
    #[serde(default)]
    pub column_lineage: BTreeMap<String, Vec<ColumnRef>>,
    /// Its definition's fingerprint in this snapshot; a state built from another fingerprint is out of date.
    #[serde(default)]
    pub definition_hash: String,
    /// A check's severity, `error` or `warn`; null for an asset.
    #[serde(default)]
    pub severity: Option<String>,
}

/// A column an asset's declaration names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DeclaredColumn {
    pub name: String,
    #[serde(default, rename = "type")]
    pub data_type: Option<String>,
    #[serde(default)]
    pub nullable: Option<bool>,
    #[serde(default)]
    pub description: Option<String>,
}

/// An upstream column a declared column reads: the node as the declaration names it (a bare asset name such as `orders`) and its column.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ColumnRef {
    pub node: String,
    pub column: String,
}

/// An asset's or check's latest success or failure on the target; a node with neither has no state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AssetNodeState {
    /// `success` or `failed`.
    pub status: String,
    pub run_id: Uuid,
    pub ended_at: Option<DateTime<Utc>>,
    /// The node's definition fingerprint in the snapshot its run built; null when that snapshot no longer lists it.
    #[serde(default)]
    pub definition_hash: Option<String>,
    /// Latest check outcomes, oldest first, including this one. Absent for assets and individual history rows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_outcomes: Vec<String>,
    /// Where in the event log the outcome was recorded; a later read starts after the newest one held.
    #[serde(default, skip_serializing)]
    #[schema(ignore)]
    pub(crate) storage_id: i64,
}

/// An asset's or check's success or failure in one run, as the node states and check results show it.
#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DecidedNode {
    pub node_key: String,
    #[serde(flatten)]
    pub state: AssetNodeState,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AssetClaim {
    pub claim_id: Uuid,
    pub request: AssetRun,
}

/// Frozen inputs of a scheduled or manual asset run, pinned to the published bundle.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetRun {
    pub run_id: Uuid,
    pub location_id: Uuid,
    pub target: String,
    pub snapshot_id: Uuid,
    pub job_key: String,
    /// The trigger that queued the run; absent for a run a person asked for.
    pub trigger_id: Option<Uuid>,
    pub tick_id: Option<Uuid>,
    /// The person who asked for a manual run; absent when the scheduler queued it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_by: Option<String>,
    #[serde(default)]
    pub priority: i64,
    /// The named snapshot whose outputs the run writes and reads; null for `default`.
    #[serde(default)]
    pub snapshot: Option<String>,
    /// Command line values in application order. Only the server resolves amounts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resource_overrides: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_job_settings: bool,
    /// Explicit --reuse, independent of each selected job's settings.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reuse: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub resolved_resources: BTreeMap<String, serde_json::Value>,
    /// The selectors a person narrowed the job with, which a run on a named snapshot resolves again on the generation it starts on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub select: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
    pub selection: std::collections::BTreeSet<String>,
    pub write_set: std::collections::BTreeSet<String>,
    pub settings: std::collections::BTreeMap<String, serde_json::Value>,
    #[serde(alias = "pools")]
    pub job_concurrency_limits:
        std::collections::BTreeMap<String, crate::declarations::models::JobConcurrencySlots>,
    /// The run a person's rerun builds again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rerun_of_run_id: Option<Uuid>,
    /// The first run of the reruns this one continues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_run_id: Option<Uuid>,
    /// A job group's run, whose members run its jobs, or a job's.
    #[serde(default = "crate::scheduler::_helpers::asset::jobs::job_kind")]
    pub kind: crate::runs::models::RunKind,
    /// The group run a member runs a job of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_run_id: Option<Uuid>,
    /// Which attempt of its job a member is, from 2 once retried.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_attempt: Option<u8>,
    /// Automatic group sweep and the earliest time it may start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry: Option<crate::runs::models::RunRetry>,
}

/// The exact extra work a person saw before confirming a member retry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RetryPlan {
    pub snapshot_id: Uuid,
    pub generation: i64,
    pub rebuild: std::collections::BTreeSet<String>,
    pub selections: BTreeMap<String, std::collections::BTreeSet<String>>,
}

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmRetry {
    pub request: crate::runs::models::RetryMemberRequest,
    pub plan: RetryPlan,
}

/// A change to an asset run, as its events store it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetChangeRequest {
    pub(crate) run_id: Uuid,
    #[serde(default)]
    pub(crate) event_id: Uuid,
    #[serde(default)]
    pub(crate) claim_id: Option<Uuid>,
    pub(crate) change: AssetChange,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AssetChange {
    RunStarted,
    RunFinished {
        outcome: Option<crate::runs::models::RunOutcome>,
        reason: String,
        #[serde(default)]
        reason_code: Option<crate::runs::models::RunReasonCode>,
    },
    /// The run process started a preparation step before its first node, such as fetching the snapshot.
    StepStarted {
        step: String,
    },
    /// The run process finished a preparation step, which took `duration_ms`.
    StepFinished {
        step: String,
        duration_ms: u64,
    },
    /// The run process started building the node; its finish follows.
    NodeStarted {
        node_key: String,
    },
    CheckStarted {
        node_key: String,
    },
    NodeFinished {
        node_key: String,
        status: crate::runs::models::RunOutcome,
    },
    CheckFinished {
        node_key: String,
        status: crate::runs::models::RunOutcome,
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
    NodeStopping {
        node_key: String,
        grace_seconds: u32,
    },
    AuditFailuresIgnored {
        count: u32,
    },
    StatementsConfirmedStopped {
        node_keys: std::collections::BTreeSet<String>,
    },
    #[serde(other)]
    Other,
}

/// The run core over asset runs: they read through it, and no route changes them through it yet.
#[derive(Debug)]
pub struct AssetRunHost;

/// An asset run as listings show it.
#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AssetRunRecord {
    pub run_id: Uuid,
    pub location_id: Uuid,
    pub target: String,
    pub snapshot_id: Uuid,
    #[serde(default)]
    pub snapshot_generation: Option<i64>,
    /// The name the run's snapshot was published under, such as `default` or a branch's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_branch: Option<String>,
    /// The generation of that name the run builds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_generation: Option<i64>,
    /// The generation of that name the run was queued on, when it started on a newer one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queued_generation: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped_versions: Vec<crate::runs::models::SkippedVersion>,
    #[serde(default)]
    pub git_revision: Option<String>,
    #[serde(default)]
    pub git_dirty: Option<bool>,
    pub job_key: Option<String>,
    /// The nodes the run selected when it was queued.
    #[serde(default)]
    pub selection: std::collections::BTreeSet<String>,
    pub kind: crate::runs::models::RunKind,
    pub origin: crate::runs::models::RunOrigin,
    pub parent_run_id: Option<Uuid>,
    pub root_run_id: Uuid,
    pub trigger_id: Option<Uuid>,
    pub trigger_name: Option<String>,
    pub tick_id: Option<Uuid>,
    pub rerun_of_run_id: Option<Uuid>,
    pub requested_by: String,
    pub requester_name: Option<String>,
    pub priority: i64,
    pub status: crate::groups::models::RunStatus,
    pub status_reason: Option<String>,
    pub queued_at: DateTime<Utc>,
    pub launched_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub cancel_requested_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub cancelled_by: Option<String>,
    #[serde(default)]
    pub canceller_name: Option<String>,
    #[serde(default)]
    pub cancel_reason: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cancel_forced: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopping_until: Option<DateTime<Utc>>,
    #[serde(default)]
    pub last_heartbeat_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub run_process_stop: Option<crate::runs::models::RunProcessStop>,
    pub node_counts_json: std::collections::BTreeMap<String, i64>,
    pub last_event_storage_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<crate::runs::models::RunQueueState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting_for: Vec<crate::runs::models::NodeWait>,
    #[serde(default)]
    pub reason_code: Option<crate::runs::models::RunReasonCode>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_waited_for: Vec<crate::group_outcomes::models::NotWaitedFor>,
}

/// One node of an asset run.
#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AssetNodeRecord {
    pub node_key: String,
    pub status: String,
    #[serde(default)]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub ended_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub error_code: Option<String>,
    #[serde(default)]
    pub warning_count: i64,
    #[serde(default)]
    pub skipped_because_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing_secret: Option<String>,
}

/// One asset run's listed nodes.
#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AssetRunNodes {
    pub run_id: Uuid,
    /// Every node of the run, rather than only those changed since the version asked about.
    pub full: bool,
    pub nodes: Vec<AssetNodeRecord>,
}

/// One event of an asset run. Only resource events include a lease and its unit.
#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AssetRunEvent {
    pub storage_id: i64,
    pub event_id: String,
    pub invocation_id: String,
    pub occurred_at: DateTime<Utc>,
    pub event_type: String,
    #[serde(default)]
    pub producer: Option<String>,
    /// The node or check the event is about.
    #[serde(default)]
    pub node_key: Option<String>,
    /// How the node, check or run ended, for an event that ends one.
    #[serde(default)]
    pub outcome: Option<String>,
    /// The reason a run ended or a cancel gave.
    #[serde(default)]
    pub message: Option<String>,
    /// The preparation step a step event is about, such as `fetched`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// How long a finished preparation step took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_microunits: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leased_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_run_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committed_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reuse_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs: Option<BTreeMap<String, serde_json::Value>>,
}

/// What an asset run recorded about how it ended; its nodes' printed output is in the run's output index.
#[derive(Clone, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AssetRunOutput {
    /// The reasons the run's events gave for its ending without success, oldest first.
    pub errors: Vec<AssetRunEvent>,
}

/// What a run's page follows of one asset run in one read: its events since the cursor given, and its output when asked.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct AssetRunFollow {
    /// Event metadata oldest first.
    pub events: Vec<AssetRunEvent>,
    pub output: crate::run_output::models::FollowedOutput,
}

/// A JSON document an asset project declared, shown as it was published.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(transparent)]
#[schema(value_type = Object)]
pub struct AssetDocument(pub serde_json::Value);

/// The values asset selectors take in one snapshot, with how many nodes each selects.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AssetVocabulary {
    /// The publication described; `None` before the first one.
    pub snapshot_id: Option<Uuid>,
    /// `tag:` values: the assets and checks with each tag.
    pub tags: Vec<crate::runs::models::VocabularyEntry>,
    /// Node kinds, `asset` and `check`, with how many of each.
    pub kinds: Vec<crate::runs::models::VocabularyEntry>,
    /// Asset and check names, one node each.
    pub names: Vec<crate::runs::models::VocabularyEntry>,
}

/// A location worker's check-in as `dgn server` keeps it: the sensor-polling instance and its target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AssetReport {
    pub event_id: Uuid,
    pub session_id: Uuid,
    pub target: String,
    #[serde(default)]
    pub health: AssetHealth,
}

/// What an asset location's report says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AssetHealth {
    #[default]
    Heartbeat,
    /// Jobs and groups this server's `job_concurrency_caps` clamp, derived by the server, never reported by a location.
    JobConcurrencyLimitCapped {
        generation: i64,
        jobs: Vec<crate::location_health::models::JobConcurrencyCapWarning>,
    },
}

/// An asset target's state: its location worker, if it ever had one, still checks in or has gone quiet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetLocationState {
    Healthy,
    /// The agent that publishes and evaluates sensors stopped checking in; the server still runs scheduled jobs.
    NotCheckingIn,
}

/// The immutable checkout a run used, even after a newer publish of its name.
#[derive(Debug, Deserialize)]
pub(crate) struct RunPublication {
    pub snapshot_id: Uuid,
    pub name: String,
    pub generation: i64,
    pub source: RunSource,
}

/// Historical runs can lack checkout metadata.
#[derive(Debug, Deserialize)]
pub(crate) struct RunSource {
    pub branch: Option<String>,
    pub commit: Option<String>,
    pub dirty: Option<bool>,
}
