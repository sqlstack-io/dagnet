use crate::runs::models::{AppendedEvent, ChangeView, NodeOutcome};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(crate) type HeldHistory<R> = (
    crate::runs::models::RunListing<R>,
    Vec<crate::runs::models::RunPageStamp>,
);

/// Verdicts for scheduling and the exact successful attempts visible at claim time.
pub(crate) type MemberInputs = (
    Vec<crate::group_outcomes::models::UpstreamOutcome>,
    BTreeMap<String, Uuid>,
);

/// Read the cancellation and grace period from a host's validated change request.
pub trait StopEvent: serde::de::DeserializeOwned {
    fn cancellation(self) -> Option<(Uuid, (String, String, bool))>;
    fn stopping(self) -> Option<(String, u32)>;
}

pub trait AdmissionRequest: serde::de::DeserializeOwned {
    fn ready_at(&self, now: chrono::DateTime<chrono::Utc>) -> bool;
    fn admission(&self) -> crate::runs::models::Admission<'_>;
}

/// Queued candidates with their local database file and whether their parent still awaits admission, plus records that failed to decode.
pub type QueuedPage<R> = (
    Vec<(crate::runs::models::QueueCandidate<R>, Option<String>, bool)>,
    Option<(Uuid, String)>,
);

/// Which runs of one location and target to list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunsListing {
    /// Newest first: at most this many, after the queue time and ID of a previous page's last run.
    Newest(u32, Option<(chrono::DateTime<chrono::Utc>, uuid::Uuid)>),
    /// Newest first like `Newest`, only the runs that select this node.
    Selecting(
        String,
        u32,
        Option<(chrono::DateTime<chrono::Utc>, uuid::Uuid)>,
    ),
    /// Queued runs in claim order, at most this many, each with its queue state.
    Queue(u32),
    Filtered(
        HistoryFilter,
        u32,
        Option<(chrono::DateTime<chrono::Utc>, Uuid)>,
    ),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryFilter {
    Job(String),
    Children(Uuid),
    LatestJob,
    LatestTrigger,
}

pub trait FamilyMember: serde::de::DeserializeOwned {
    fn run_id(&self) -> Uuid;
    fn version(&self) -> i64;
    fn status(&self) -> crate::groups::models::RunStatus;
    fn is_group(&self) -> bool;
}

/// A pinned execution identifying the scope to audit when a rerun is published.
pub trait RerunExecution: AdmissionRequest + serde::Serialize {
    fn job_key(&self) -> Option<&str>;
}

/// A run process's claim carries the host's pinned request on the wire.
pub trait RunProcessClaim: serde::Serialize {
    type Request: AdmissionRequest;
    fn claimed(claim_id: Uuid, request: Self::Request, job_group_key: Option<String>) -> Self;
    fn claim_id(&self) -> Uuid;
    fn request(&self) -> &Self::Request;
}

/// A range of run ends, from its start up to its end when it has one.
pub type EndedRange = (
    chrono::DateTime<chrono::Utc>,
    Option<chrono::DateTime<chrono::Utc>>,
);

/// The `(message, phase)` failure and the warnings a node's finishing fact reports.
pub type NodeReport = ((Option<String>, Option<String>), Vec<String>);

/// A failed node's error text and failure phase, both `None` once its fact was pruned or when this release can't read it.
pub type NodeFailure = (Option<String>, Option<String>);

/// Each group node's outcome and the node whose failure skipped it, by node key, as `run_verdict` reads them.
pub(crate) type GroupNodeFacts =
    BTreeMap<String, (crate::runs::models::NodeOutcome, Option<String>)>;

/// How a group run whose members have all ended ends.
#[derive(Debug)]
pub(crate) enum GroupVerdict {
    /// Someone cancelled the group run.
    Cancelled,
    Failed,
    /// Members were cancelled, and nothing failed: the group ends cancelled, naming them.
    MembersCancelled,
    Warn,
    Success,
}

/// One scheduler event of a listed run, read once for the listing: its type, its run and its payload.
pub type SchedulerEvent = (String, uuid::Uuid, serde_json::Value);

/// Each listed node's materialization, by snapshot and node key.
pub type NodeMaterializations = BTreeMap<Uuid, BTreeMap<String, String>>;

/// A job's `[retry]` policy, if it has one; an error when its snapshot's declarations can't be read.
pub type FailurePolicy = Result<Option<crate::declarations::models::OnFailure>, ControlError>;

/// The nodes a run builds, and the nodes it writes.
pub type NodeScope = (BTreeSet<String>, BTreeSet<String>);

/// A run's and its member runs' nodes changed since a version: the version the answer brings a page to, whether it holds every node, and the runs' nodes.
pub type NodeChanges<N> = (i64, bool, Vec<N>);

/// A host hook's future, boxed so a hook may publish run changes that call hooks again.
pub type HookFuture<'a, T> =
    std::pin::Pin<Box<dyn Future<Output = Result<T, ControlError>> + Send + 'a>>;

/// A run change the host stores, as the run core reads it.
pub trait RunChangeKind:
    Clone + serde::Serialize + serde::de::DeserializeOwned + Send + Sync
{
    /// The change by reference, as the run core matches on it.
    fn view(&self) -> ChangeView<'_>;
    /// The event type the change is recorded under.
    fn event_type(&self) -> &'static str;
    /// Work inside the run moved on, leaving the run's own status as it was.
    fn is_progress(&self) -> bool;
    /// The change a stored fact's payload holds; none when the fact is gone, such as after its history was pruned.
    fn stored(payload: &serde_json::Value) -> Result<Option<Self>, ControlError>;
    /// The failure and warnings a node's finishing fact reports; neither for any other change.
    fn node_report(self) -> NodeReport;
    /// The error text and failure phase a node's finishing fact gives it.
    fn node_failure(self) -> NodeFailure;
    /// The node or check the change is about, keyed `<kind>:<name>`.
    fn node_key(&self) -> Option<&str>;
    /// The node or check the change finishes, and how it ended.
    fn finished_node(&self) -> Option<(&str, NodeOutcome)>;
    /// The change that ends a node the run core decided on, such as a group's node as its members left it: no action, warnings or soft skip.
    fn node_ended(end: crate::runs::models::NodeEnd) -> Self;
    /// Someone, such as the server for a group, asked to cancel the run.
    fn cancel_requested(actor: String, reason: String) -> Self;
    /// The run started.
    fn started() -> Self;
    /// The scheduler's mark that the run process went silent.
    fn unresponsive() -> Self;
    /// The run process reported in again after going silent.
    fn recovered() -> Self;
    /// The run's members ignored `count` audit failures between them.
    fn audit_failures_ignored(count: u32) -> Self;
    /// A person's cancel that kills the run process now.
    fn force_cancel_requested(actor: String, reason: String) -> Self;
    /// A person's confirmation that a lost run's statements stopped, clearing `node_keys`.
    fn statements_confirmed_stopped(
        actor: String,
        from: crate::lost_runs::models::ConfirmedFrom,
        reason: String,
        node_keys: BTreeSet<String>,
    ) -> Self;
    /// The change that ends a run the run core decided on, without an exit code or help.
    fn run_ended(
        outcome: crate::runs::models::RunOutcome,
        reason: String,
        reason_code: Option<crate::runs::models::RunReasonCode>,
    ) -> Self;
}

/// A run process's or the server's change to one run, as the run core reads it.
pub trait ChangeRequestFields:
    crate::runs::types::StopEvent + serde::Serialize + Clone + Send + Sync
{
    type Change: RunChangeKind;
    fn event_id(&self) -> Uuid;
    fn run_id(&self) -> Uuid;
    fn claim_id(&self) -> Option<Uuid>;
    fn change(&self) -> &Self::Change;
    /// A change the server itself makes to run `run_id`, under the run's `claim_id` when it has one.
    fn server_change(event_id: Uuid, ids: (Uuid, Option<Uuid>), change: Self::Change) -> Self;
}

/// A run as the host stores and lists it, read and filled in by the run core.
pub trait RunRecordFields: Send + Sync {
    fn run_id(&self) -> Uuid;
    /// Someone asked to cancel the run.
    fn cancel_requested(&self) -> bool;
    /// Record until when the run's steps are stopping and, when someone cancelled it, who, why and whether they forced it.
    fn set_cancellation(
        &mut self,
        stopping_until: Option<chrono::DateTime<chrono::Utc>>,
        cancellation: Option<crate::runs::models::Cancellation>,
    );
    fn kind(&self) -> crate::runs::models::RunKind;
    fn status(&self) -> crate::groups::models::RunStatus;
    /// The group run a member belongs to; none for any other run.
    fn parent_run_id(&self) -> Option<Uuid>;
    /// Record the node counts by status a started group shows.
    fn set_node_counts(&mut self, counts: BTreeMap<String, i64>);
    /// The run's place in the queue and why it waits there.
    fn set_queue(&mut self, queue: crate::runs::models::RunQueueState);
    /// The nodes the run waits to write, with the runs holding them.
    fn set_waiting_for(&mut self, waits: Vec<crate::runs::models::NodeWait>);
    /// Record how the server stopped the run process.
    fn set_run_process_stop(&mut self, stop: Option<crate::runs::models::RunProcessStop>);
    /// Record what a group member read without waiting for when it started.
    fn set_not_waited_for(&mut self, facts: Vec<crate::group_outcomes::models::NotWaitedFor>);
    /// Record why the run ended as it did and the help its run process sent on its failure.
    fn set_reason(
        &mut self,
        reason_code: Option<crate::runs::models::RunReasonCode>,
        help: Option<String>,
    );
}

/// A node of a listed run, as the run core reads and fills it in.
pub trait ListedNodeFields: Send + Sync {
    fn node_key(&self) -> &str;
    fn status(&self) -> &str;
    fn rows_affected(&self) -> Option<i64>;
    fn table_rows(&self) -> Option<i64>;
    fn no_change_reason(&self) -> Option<&str>;
    fn skipped_because_of(&self) -> Option<&str>;
    fn warning_count(&self) -> i64;
    fn started_at(&self) -> Option<chrono::DateTime<chrono::Utc>>;
    fn error_code(&self) -> Option<&str>;
    /// Record the run process's message for a node that failed unstarted for a missing secret.
    fn set_missing_secret(&mut self, message: Option<String>);
}

/// One listed run's nodes, as the run core reads and fills them in.
pub trait ListedRunNodesFields: Send + Sync {
    type Node: ListedNodeFields;
    fn run_id(&self) -> Uuid;
    fn nodes(&self) -> &[Self::Node];
    fn nodes_mut(&mut self) -> &mut [Self::Node];
    /// Run `run_id`'s `nodes`, all of them when `whole`.
    fn listed(run_id: Uuid, whole: bool, nodes: Vec<Self::Node>) -> Self;
    fn into_nodes(self) -> Vec<Self::Node>;
}

/// The host a run core stores its runs' events in.
pub trait RunHost: Send + Sync + 'static {
    /// A run's frozen request, as its row stores it.
    type Request: RunRequestFields + std::fmt::Debug + serde::de::DeserializeOwned;
    /// A change to a run, as its events store it.
    type Change: RunChangeKind;
    /// A run process's or the server's change to one run.
    type ChangeRequest: ChangeRequestFields<Change = Self::Change>;
    /// A run process's claim on a run.
    type Claim: crate::runs::types::RunProcessClaim<Request = Self::Request>;
    /// The reason a run whose snapshot can't be read ends failed.
    const UNREADABLE_SNAPSHOT: &'static str;
    /// How the reason of a run whose stored record can't be read starts.
    const RUN_RECORD_UNREADABLE: &'static str;
    /// Why the server can't run snapshot `snapshot_id`, because another release than its own published it; none when it can.
    fn release_mismatch(
        transaction: ControlTransaction,
        snapshot_id: Uuid,
    ) -> impl Future<Output = Result<(ControlTransaction, Option<String>), ControlError>> + Send;
    /// A run's row, as its listings show it.
    type Record: RunRecordFields + crate::runs::types::FamilyMember + Send;
    /// The columns a listed run's row reads beyond the run core's own, from `runs r` and `snapshots s`.
    const RUN_FIELDS: &'static str;
    /// The `run_nodes` kinds a run's node list, node changes and node errors show, as a SQL list such as `'node'`.
    const LISTED_NODE_KINDS: &'static str;
    /// Hosts with named publications keep branch builds out of scheduled node history.
    const DEFAULT_SNAPSHOT_NAME: Option<&'static str> = None;
    /// A run's listed nodes.
    type RunNodes: ListedRunNodesFields<Node = Self::NodeRecord>;
    /// The tables a run process invocation's rows are stored in, each with an `invocation_id` and an `invocation_started_at`.
    fn invocation_tables() -> Vec<&'static str>;
    /// Add to listed `runs` what the host reads about them from its own stores.
    fn describe_records(
        transaction: ControlTransaction,
        runs: Vec<Self::Record>,
    ) -> impl Future<Output = Result<(ControlTransaction, Vec<Self::Record>), ControlError>> + Send;
    /// Add to listed `runs` what the host reads from their scheduler `events`.
    fn describe_events(
        runs: Vec<Self::Record>,
        events: &[SchedulerEvent],
    ) -> Result<Vec<Self::Record>, ControlError>;
    /// A run's node row, as its listings show it.
    type NodeRecord: ListedNodeFields
        + Clone
        + std::fmt::Debug
        + serde::Serialize
        + serde::de::DeserializeOwned;
    /// The jobs, groups and triggers a snapshot declares, as the run core reads them.
    type Definitions: std::fmt::Debug + Send + Sync;
    /// A job's own declaration, which a group's flattens.
    type Job: std::fmt::Debug + Send + Sync;
    /// The group a group run runs, from its request or the snapshot's `definitions`.
    fn group_declaration<'a>(
        request: &'a Self::Request,
        definitions: &'a Self::Definitions,
    ) -> Option<&'a crate::groups::models::JobGroupDefinition<Self::Job>>;
    /// What checking one version against a member learns that the next check reuses, such as the starter's roles.
    type FitCache: Default + Send;
    /// The event a group run records a version one of its members passed over under.
    const VERSION_SKIPPED_EVENT: &'static str;
    /// The event a group run records a member starting on a newer version than the group under.
    const MEMBER_NEWER_VERSION_EVENT: &'static str;
    /// Whether the version in `row` can serve member `request` of group run `parent`, frozen again from it.
    fn refit_member(
        transaction: ControlTransaction,
        runs: (&Self::Request, &Self::Request),
        version: (&dagnet_store::store::types::Row, &mut Self::FitCache),
    ) -> impl Future<
        Output = Result<
            (
                ControlTransaction,
                crate::runs::models::VersionFit<Self::Request>,
            ),
            ControlError,
        >,
    > + Send;
    /// The request run `request`, outside any group, starts with on a newer published version, with each newer version it passed over, newest first; none to start as queued.
    fn start_on_newest(
        transaction: ControlTransaction,
        request: &Self::Request,
    ) -> impl Future<Output = Result<(ControlTransaction, NewerStart<Self::Request>), ControlError>> + Send
    {
        let _ = request;
        async move { Ok((transaction, None)) }
    }
    /// The version policy of group run `group`; none for every other run or when its snapshot can't be read.
    fn version_policy(
        transaction: ControlTransaction,
        group: &Self::Request,
    ) -> impl Future<
        Output = Result<
            (
                ControlTransaction,
                Option<crate::groups::models::VersionPolicy>,
            ),
            ControlError,
        >,
    > + Send;
    /// Every node the `selection` of snapshot `snapshot_id` reads.
    fn node_inputs(
        transaction: ControlTransaction,
        snapshot_id: Uuid,
        selection: &BTreeSet<String>,
    ) -> impl Future<Output = Result<(ControlTransaction, BTreeSet<String>), ControlError>> + Send;
    /// The platform event, by type and payload, that member `request` of group run `group` passed over version `skip`, starting on `generation`.
    fn version_skipped(
        request: &Self::Request,
        group: (Uuid, i64),
        skip: &crate::runs::models::SkippedVersion,
    ) -> (&'static str, serde_json::Value);
    /// The platform event, by type and payload, that a sandbox worker couldn't launch run `request` under `claim_id`, with its `code`.
    fn launch_failed(
        request: &Self::ChangeRequest,
        claim_id: Uuid,
        code: &str,
    ) -> (&'static str, serde_json::Value);
    /// Record that run `request` ended with `outcome` without succeeding, for alerts and Recall.
    fn run_failed<'a>(
        transaction: ControlTransaction,
        ended: (&'a Self::ChangeRequest, crate::runs::models::RunOutcome),
        origin: Option<&'a str>,
    ) -> HookFuture<'a, ControlTransaction>;
    /// The `[retry]` policy of job `job_key` in snapshot `snapshot_id`, or of the group of that name when `groups` and no job has it; an error when the snapshot's declarations can't be read.
    fn failure_policy(
        transaction: ControlTransaction,
        snapshot_id: Uuid,
        job_key: &str,
        groups: bool,
    ) -> impl Future<Output = Result<(ControlTransaction, FailurePolicy), ControlError>> + Send;
    /// The nodes a rerun of `nodes` of run `source` builds and writes.
    fn rerun_scope(
        transaction: ControlTransaction,
        source: &Self::Request,
        nodes: &BTreeSet<String>,
    ) -> impl Future<Output = Result<(ControlTransaction, NodeScope), ControlError>> + Send;
    /// The request of `rerun`, frozen from its source run for the person or scheduler in `context`.
    fn frozen_rerun(
        transaction: ControlTransaction,
        context: &dagnet_auth::credentials::models::AuditContext,
        rerun: &crate::runs::models::RerunRequest,
    ) -> impl Future<Output = Result<(ControlTransaction, Self::Request), ControlError>> + Send;
    /// The request of automatic retry `retry_id` of `nodes` of run `source_run_id`, for `reason`.
    fn frozen_retry(
        transaction: ControlTransaction,
        ids: (Uuid, Uuid),
        retry: (&BTreeSet<String>, String),
    ) -> impl Future<Output = Result<(ControlTransaction, Self::Request), ControlError>> + Send;
    /// Queue `request`, and a group's members after it.
    fn queue_run(
        transaction: ControlTransaction,
        request: &Self::Request,
    ) -> impl Future<Output = Result<ControlTransaction, ControlError>> + Send;
    /// A refused automatic retry must not roll back the group's terminal verdict.
    fn queue_group_retry(
        transaction: ControlTransaction,
        request: &Self::Request,
    ) -> impl Future<Output = Result<(ControlTransaction, Option<String>), ControlError>> + Send
    {
        let queued = Self::queue_run(transaction, request);
        async move { Ok((queued.await?, None)) }
    }
    /// The nodes of `source` downstream of its failed node `failed`, and the other selected nodes they read.
    fn retry_reads(
        store: &dagnet_store::store::models::ControlStore,
        source: &Self::Request,
        failed: &str,
    ) -> impl Future<Output = Result<(BTreeSet<String>, BTreeSet<String>), ControlError>> + Send;
    /// Attempted nodes whose own retry policy replaces the job default and prevents partial member recovery.
    fn self_retried_nodes(
        _store: &dagnet_store::store::models::ControlStore,
        _source: &Self::Request,
        _attempted: &BTreeSet<String>,
    ) -> impl Future<Output = Result<BTreeSet<String>, ControlError>> + Send {
        std::future::ready(Ok(BTreeSet::new()))
    }
    /// The `open` nodes of snapshot `snapshot_id` that the `failed` ones block.
    fn blocked_nodes(
        store: &dagnet_store::store::models::ControlStore,
        snapshot_id: Uuid,
        nodes: (&BTreeSet<String>, &BTreeSet<String>),
    ) -> impl Future<Output = Result<BTreeSet<String>, ControlError>> + Send;
    /// Authorize the person in `credentials` to take `action` on run `request`: the context their audit records.
    fn authorize_run(
        transaction: ControlTransaction,
        credentials: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        run: (&Self::Request, crate::runs::models::RunAction),
    ) -> impl Future<
        Output = Result<
            (
                ControlTransaction,
                dagnet_auth::credentials::models::AuditContext,
            ),
            ControlError,
        >,
    > + Send;
    /// Authorize the person in `credentials` to take `action` on every run of `requests`, which are in target order; the first refusal is audited.
    fn authorize_runs(
        transaction: ControlTransaction,
        credentials: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        runs: (&[Self::Request], crate::runs::models::RunAction),
    ) -> impl Future<Output = Result<ControlTransaction, ControlError>> + Send;
    /// Authorize cancellation against the frozen run, checking general cancel authority before disclosing a missing run.
    fn authorize_run_cancel(
        transaction: ControlTransaction,
        credentials: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        run_id: Uuid,
    ) -> impl Future<
        Output = Result<
            (
                ControlTransaction,
                dagnet_auth::credentials::models::AuditContext,
            ),
            ControlError,
        >,
    > + Send {
        async move {
            use crate::runs::models::RunAction;
            use dagnet_store::store::main::query::query;
            use dagnet_store::store::models::Parameter;
            let (transaction, rows) = query(
                transaction,
                "SELECT request_json FROM {prefix}runs WHERE run_id=$1",
                vec![Parameter::Id(run_id)],
            )
            .await?;
            let Some(row) = rows.into_iter().next() else {
                Self::authorize_action(transaction, credentials, RunAction::Cancel).await?;
                return Err(ControlError::Invalid("run does not exist".into()));
            };
            let frozen: Self::Request = serde_json::from_value(row["request_json"].clone())
                .map_err(|error| ControlError::Invalid(error.to_string()))?;
            Self::authorize_run(transaction, credentials, (&frozen, RunAction::Cancel)).await
        }
    }
    /// Authorize the person in `credentials` to take `action` on some run, for a request whose run doesn't exist.
    fn authorize_action(
        transaction: ControlTransaction,
        credentials: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        action: crate::runs::models::RunAction,
    ) -> impl Future<Output = Result<ControlTransaction, ControlError>> + Send;
    /// The next attempt `run_id` of member `latest`, its attempt `attempt`, of the nodes it builds and writes, requested by `requested_by` or else by whoever requested `latest`.
    fn next_attempt(
        latest: &Self::Request,
        ids: (Uuid, u8),
        scope: NodeScope,
        requested_by: Option<&str>,
    ) -> Self::Request;
    /// Add `built` nodes writing `writes` of `source` to its queued automatic retry `queued`.
    fn widen_retry(
        queued: Self::Request,
        source: &Self::Request,
        added: (&BTreeSet<String>, BTreeSet<String>),
    ) -> Self::Request;
    /// Narrow queued automatic retry `retry` to the nodes it builds and writes.
    fn narrow_retry(
        retry: Self::Request,
        scope: (BTreeSet<String>, BTreeSet<String>),
    ) -> Self::Request;
    /// Member `source`'s automatic retry `retry_id`, its attempt `attempt`, of the nodes it builds and writes, under `retry`.
    fn member_retry(
        source: &Self::Request,
        ids: (Uuid, u8),
        scope: (BTreeSet<String>, BTreeSet<String>),
        retry: crate::runs::models::RunRetry,
    ) -> Self::Request;
    /// The document kinds a snapshot's declarations are stored as.
    const DEFINITION_DOCUMENTS: &'static [&'static str];
    /// The declarations snapshot `snapshot_id` froze, from its definition document rows.
    fn decode_definitions(
        snapshot_id: Uuid,
        rows: Vec<dagnet_store::store::types::Row>,
    ) -> impl Future<Output = Result<Self::Definitions, ControlError>> + Send;
    /// Write one line to the server's log.
    fn log(line: &str);
    /// The declarations snapshot `snapshot_id` froze.
    fn definitions(
        transaction: ControlTransaction,
        snapshot_id: Uuid,
    ) -> impl Future<Output = Result<(ControlTransaction, Self::Definitions), ControlError>> + Send;
    /// How the plan the run reports may change its nodes.
    fn planned_nodes(request: &Self::Request) -> crate::runs::models::PlannedNodes;
    /// How the keys of checks, which get their node rows from their facts once they run, start.
    const CHECK_KEY_PREFIX: &'static str;
    /// The request's own frozen inputs rewrite history, which its stored row records.
    fn rewrites_own_history(request: &Self::Request) -> bool;
    /// Each listed node's materialization, by snapshot, where its definition names one.
    fn node_materializations(
        transaction: ControlTransaction,
        listed: &BTreeMap<Uuid, BTreeSet<String>>,
    ) -> impl Future<Output = Result<(ControlTransaction, NodeMaterializations), ControlError>> + Send;
    /// Each snapshot's local database file, for the targets that open one from a single process.
    fn database_files(
        transaction: ControlTransaction,
        snapshot_ids: &BTreeSet<Uuid>,
    ) -> impl Future<Output = Result<(ControlTransaction, BTreeMap<Uuid, String>), ControlError>> + Send;
    /// Store one event after the last one of its invocation.
    fn append_event(
        transaction: ControlTransaction,
        event: crate::events::models::ControlEvent<'_>,
    ) -> impl Future<Output = Result<(ControlTransaction, AppendedEvent), ControlError>> + Send;
    /// Store new events of one invocation in a fixed number of statements; each event's storage ID, in order.
    fn append_events<'a>(
        transaction: ControlTransaction,
        invocation: (&'a str, Vec<crate::events::models::ControlEvent<'a>>),
    ) -> impl Future<Output = Result<(ControlTransaction, Vec<i64>), ControlError>> + Send;
    /// Store events of any number of invocations in statements that do not grow with their number; each event's outcome, in order.
    fn append_events_of_runs(
        transaction: ControlTransaction,
        events: Vec<crate::events::models::ControlEvent<'_>>,
    ) -> impl Future<Output = Result<(ControlTransaction, Vec<AppendedEvent>), ControlError>> + Send;
}

/// A run's frozen request, as the run core reads and changes it.
pub trait RunRequestFields:
    crate::runs::types::AdmissionRequest + Clone + serde::Serialize + Send + Sync
{
    /// The job concurrency limits the run takes slots of, by name.
    fn job_concurrency_limits(
        &self,
    ) -> &BTreeMap<String, crate::declarations::models::JobConcurrencySlots>;
    fn job_concurrency_limits_mut(
        &mut self,
    ) -> &mut BTreeMap<String, crate::declarations::models::JobConcurrencySlots>;
    fn run_id(&self) -> Uuid;
    fn snapshot_id(&self) -> Uuid;
    /// The nodes the run selects.
    fn selection(&self) -> &BTreeSet<String>;
    /// The nodes the run writes.
    fn write_set(&self) -> &BTreeSet<String>;
    /// The target the run builds.
    fn target(&self) -> &str;
    fn location_id(&self) -> Uuid;
    /// The job the run runs, when it runs one.
    fn job_key(&self) -> Option<&str>;
    /// The group run a member belongs to.
    fn parent_run_id(&self) -> Option<Uuid>;
    /// Which attempt of its job a group member is.
    fn member_attempt(&self) -> Option<u8>;
    /// The automatic retry the run is, when it is one.
    fn retry(&self) -> Option<crate::runs::models::RunRetry>;
    fn set_retry(&mut self, retry: Option<crate::runs::models::RunRetry>);
    fn set_snapshot_id(&mut self, snapshot_id: Uuid);
    fn set_selection(&mut self, selection: BTreeSet<String>);
    fn set_scope(&mut self, scope: NodeScope);
    /// Who asked for the run.
    fn requested_by(&self) -> &str;
    fn set_requested_by(&mut self, requested_by: String);
    fn kind(&self) -> crate::runs::models::RunKind;
    fn priority(&self) -> i64;
    /// The first run of the chain of reruns this one belongs to.
    fn chain_run_id(&self) -> Option<Uuid>;
    /// The run this one reruns.
    fn rerun_of_run_id(&self) -> Option<Uuid>;
    fn origin(&self) -> crate::runs::models::RunOrigin;
    /// The inputs the run reads that an earlier member built on an older version and have changed since.
    fn stale_reads(&self) -> &[crate::runs::models::StaleRead];
    fn set_stale_reads(&mut self, reads: Vec<crate::runs::models::StaleRead>);
    /// The request as its queued row stores it, with `pending` nodes and the `stored` request.
    fn queued_run(
        &self,
        pending: usize,
        stored: serde_json::Value,
    ) -> crate::runs::models::QueuedRun<'_>;
}

/// A queued member that ends skipped, with the job it depends on that ended without success, the root cause first.
pub(crate) type MemberSkip<'a, R> = (&'a R, crate::groups::models::JobGroupMember<'a>);

/// Nodes' project paths, by their run's snapshot and their key.
pub type NodePaths = BTreeMap<(Uuid, String), String>;

/// A page of a run's events: after this storage cursor, at most this many, of these types or of every type when empty.
pub type RunEventPage<'a> = (i64, u32, &'a [String]);

/// What a host adds to the run core's reads for a person: the runs as that person may see them, and the lineage between a run's nodes.
pub trait RunReadHost: RunHost {
    /// Opt in to sharing a page until a change arrives. Each reader gets a copy for `shown_runs`.
    fn copy_run_page(_runs: &[Self::Record]) -> Option<Vec<Self::Record>> {
        None
    }

    /// `runs` as the person sees them on the target, whose current nodes are `nodes`.
    fn shown_runs(
        transaction: ControlTransaction,
        principal_id: Uuid,
        target: (Uuid, &str, BTreeSet<String>),
        runs: Vec<Self::Record>,
    ) -> impl Future<Output = Result<(ControlTransaction, Vec<Self::Record>), ControlError>> + Send;
    /// A run's event metadata, as its history pages show it.
    type Event: serde::Serialize + Send;
    /// The events of the run's invocations in `scope` after storage cursor `after`, oldest first, at most `limit`, of `types` or of every type when empty.
    fn run_events(
        transaction: ControlTransaction,
        scope: &crate::evidence::models::RunRecallScope,
        page: RunEventPage<'_>,
    ) -> impl Future<Output = Result<(ControlTransaction, Vec<Self::Event>), ControlError>> + Send;
    /// What a run printed and the errors it recorded, which can quote data.
    type Output: serde::Serialize + Send;
    fn run_output(
        transaction: ControlTransaction,
        scope: &crate::evidence::models::RunRecallScope,
    ) -> impl Future<Output = Result<(ControlTransaction, Self::Output), ControlError>> + Send;
    /// What the audit of one read of `output` records about it, such as its line count.
    fn output_summary(output: &Self::Output) -> serde_json::Value;
    /// Each node's project path, by its run's snapshot and its key, where the snapshot records one.
    fn node_paths(
        transaction: ControlTransaction,
        nodes: BTreeMap<Uuid, BTreeSet<String>>,
    ) -> impl Future<Output = Result<(ControlTransaction, NodePaths), ControlError>> + Send;
    /// Edges between the nodes of the run and its member runs.
    fn run_edges(
        transaction: ControlTransaction,
        run_id: Uuid,
    ) -> impl Future<
        Output = Result<
            (ControlTransaction, Vec<crate::runs::models::RunEdgeRecord>),
            ControlError,
        >,
    > + Send;
}

/// The request a run starts with on a newer version, with each newer version it passed over; none to start as queued.
pub type NewerStart<R> = Option<(R, Vec<crate::runs::models::SkippedVersion>)>;

/// Every key a selection picks, sorted, or why the host refuses its selectors.
pub type Evaluated = Result<Vec<String>, Box<crate::runs::models::SelectionProblem>>;
/// Past runs by the ID as given, or why one can't be read.
pub type PastRunsFound<R> = Result<BTreeMap<String, R>, String>;

/// The host evaluates selector text against a target's current publication and describes what its selectors can name.
pub trait SelectionHost: Send + Sync + 'static {
    /// The form of one publication the host evaluates selections against.
    type Publication: Send + Sync + 'static;
    /// The values each of the host's selector types takes, with the publication described.
    type Vocabulary: serde::Serialize + Default + Send + 'static;
    /// What one past run selected, failed and skipped, for selectors naming past runs.
    type PastRun: serde::Serialize + Send + 'static;
    /// Selected keys starting with it are audits, counted apart; `None` when the host has none.
    const AUDIT_KEY_PREFIX: Option<&'static str>;
    /// Snapshot `snapshot_id` of `scope` in the form selections evaluate against.
    fn publication(
        &self,
        transaction: ControlTransaction,
        current: ((Uuid, &str), Uuid),
    ) -> impl Future<
        Output = Result<(ControlTransaction, std::sync::Arc<Self::Publication>), ControlError>,
    > + Send;
    /// Every key `select` (or everything) less `exclude` picks in `publication`, sorted, or why the host refuses the selectors.
    fn evaluate(
        &self,
        transaction: ControlTransaction,
        target: ((Uuid, &str), &Self::Publication),
        selectors: (&str, &str),
    ) -> impl Future<Output = Result<(ControlTransaction, Evaluated), ControlError>> + Send;
    /// The values each selector type takes in `publication`, which is snapshot `snapshot_id`.
    fn vocabulary(
        &self,
        publication: (Uuid, &Self::Publication),
    ) -> impl Future<Output = Result<Self::Vocabulary, ControlError>> + Send;
    /// The project's variables in snapshot `snapshot_id`, with values only when `principal` may read them over `nodes`.
    fn variables(
        &self,
        transaction: ControlTransaction,
        reader: (Uuid, (Uuid, &str), BTreeSet<String>),
        snapshot_id: Uuid,
    ) -> impl Future<
        Output = Result<
            (ControlTransaction, crate::runs::models::SelectionVariables),
            ControlError,
        >,
    > + Send;
    /// The runs `ids` name in `scope`, by the ID as given, or why one can't be read.
    fn past_runs(
        &self,
        transaction: ControlTransaction,
        scope: (Uuid, &str),
        ids: &BTreeSet<String>,
    ) -> impl Future<
        Output = Result<(ControlTransaction, PastRunsFound<Self::PastRun>), ControlError>,
    > + Send;
}

/// The host supplies permission names and keeps its own execution scopes.
pub trait RunPermission: Sized {
    const RERUN: Self;
    const CANCEL: Self;
    fn for_run(action: crate::runs::models::RunAction) -> Self {
        use crate::runs::models::RunAction;
        match action {
            RunAction::Rerun => Self::RERUN,
            RunAction::Cancel => Self::CANCEL,
        }
    }
}
