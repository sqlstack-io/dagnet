//! The smallest host the generic run core accepts: plain runs with no definitions, groups or retries.

use crate::location_helpers::create_location;
use crate::runs::test_types::{
    FakeChange, FakeChangeRequest, FakeClaim, FakeHost, FakeNode, FakeNodes, FakeRecord,
    FakeRequest,
};
use dagnet_server::declarations::models::JobConcurrencySlots;
use dagnet_server::groups::models::RunStatus;
use dagnet_server::lost_runs::models::ConfirmedFrom;
use dagnet_server::runs::models::{
    Admission, ChangeView, FinishedNodeView, NodeEnd, NodeOutcome, QueuedRun, RunKind, RunOrigin,
    RunOutcome, RunReasonCode, RunRetry, StaleRead,
};
use dagnet_server::runs::types::{
    AdmissionRequest, ChangeRequestFields, FamilyMember, NodeFailure, NodeReport, NodeScope,
    RunChangeKind, RunHost, RunProcessClaim, RunReadHost, RunRecordFields, RunRequestFields,
    StopEvent,
};
use dagnet_server::scheduler::models::{AssetRunHost, AssetRunRecord};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

impl AdmissionRequest for FakeRequest {
    fn ready_at(&self, now: chrono::DateTime<chrono::Utc>) -> bool {
        self.retry.is_none_or(|retry| retry.not_before <= now)
    }
    fn admission(&self) -> Admission<'_> {
        Admission {
            priority: self.priority,
            snapshot_id: self.snapshot_id,
            group: self.group.is_some(),
            run_id: self.run_id,
            location_id: self.location_id,
            target: &self.target,
            parent_run_id: self.parent_run_id,
            exclusive_job: self.job_key.as_deref().filter(|_| self.exclusive),
            job_concurrency_limits: &self.job_concurrency_limits,
            write_set: &self.selection,
        }
    }
}

impl RunRequestFields for FakeRequest {
    fn job_concurrency_limits(&self) -> &BTreeMap<String, JobConcurrencySlots> {
        &self.job_concurrency_limits
    }
    fn job_concurrency_limits_mut(&mut self) -> &mut BTreeMap<String, JobConcurrencySlots> {
        &mut self.job_concurrency_limits
    }
    fn run_id(&self) -> Uuid {
        self.run_id
    }
    fn snapshot_id(&self) -> Uuid {
        self.snapshot_id
    }
    fn selection(&self) -> &BTreeSet<String> {
        &self.selection
    }
    fn write_set(&self) -> &BTreeSet<String> {
        &self.selection
    }
    fn target(&self) -> &str {
        &self.target
    }
    fn location_id(&self) -> Uuid {
        self.location_id
    }
    fn job_key(&self) -> Option<&str> {
        self.job_key.as_deref()
    }
    fn parent_run_id(&self) -> Option<Uuid> {
        self.parent_run_id
    }
    fn member_attempt(&self) -> Option<u8> {
        self.member_attempt
    }
    fn retry(&self) -> Option<RunRetry> {
        self.retry
    }
    fn set_retry(&mut self, retry: Option<RunRetry>) {
        self.retry = retry;
    }
    fn set_snapshot_id(&mut self, snapshot_id: Uuid) {
        self.snapshot_id = snapshot_id;
    }
    fn set_selection(&mut self, selection: BTreeSet<String>) {
        self.selection = selection;
    }
    fn set_scope(&mut self, (selection, _): NodeScope) {
        self.selection = selection;
    }
    fn requested_by(&self) -> &str {
        &self.requested_by
    }
    fn set_requested_by(&mut self, requested_by: String) {
        self.requested_by = requested_by;
    }
    fn kind(&self) -> RunKind {
        match (&self.group, &self.job_key) {
            (Some(_), _) => RunKind::JobGroup,
            (None, Some(_)) => RunKind::Job,
            (None, None) => RunKind::Adhoc,
        }
    }
    fn priority(&self) -> i64 {
        self.priority
    }
    fn chain_run_id(&self) -> Option<Uuid> {
        self.chain_run_id
    }
    fn rerun_of_run_id(&self) -> Option<Uuid> {
        self.rerun_of_run_id
    }
    fn origin(&self) -> RunOrigin {
        self.origin.unwrap_or(RunOrigin::Manual)
    }
    fn stale_reads(&self) -> &[StaleRead] {
        &self.stale_reads
    }
    fn set_stale_reads(&mut self, reads: Vec<StaleRead>) {
        self.stale_reads = reads;
    }
    fn queued_run(&self, pending: usize, stored: serde_json::Value) -> QueuedRun<'_> {
        QueuedRun {
            admission: self.admission(),
            image_id: None,
            kind: self.kind().as_str(),
            origin: "manual",
            job_key: self.job_key.as_deref(),
            root_run_id: self.parent_run_id.unwrap_or(self.run_id),
            trigger_id: None,
            tick_id: None,
            rerun_of_run_id: self.rerun_of_run_id,
            requested_by: &self.requested_by,
            selection: &self.selection,
            pending,
            stored,
        }
    }
}

impl RunChangeKind for FakeChange {
    fn view(&self) -> ChangeView<'_> {
        match self {
            Self::Launched { container_id } => ChangeView::Launched {
                container_id: container_id.as_deref(),
            },
            Self::LaunchFailed { code } => ChangeView::LaunchFailed { code },
            Self::Started => ChangeView::Started,
            Self::NodeStarted { node_key } => ChangeView::NodeStarted { node_key },
            Self::NodeStopping {
                node_key,
                grace_seconds,
            } => ChangeView::NodeStopping {
                node_key,
                grace_seconds: *grace_seconds,
            },
            Self::NodeFinished {
                node_key,
                outcome,
                skipped_because_of,
                error_code,
                ..
            } => ChangeView::NodeFinished(FinishedNodeView {
                node_key,
                outcome: *outcome,
                rows_affected: None,
                table_rows: None,
                no_change_reason: None,
                error_code: error_code.as_deref(),
                skipped_because_of: skipped_because_of.as_deref(),
                action: None,
                warning_count: 0,
                soft_skip: false,
            }),
            Self::Unresponsive => ChangeView::Unresponsive,
            Self::Recovered => ChangeView::Recovered,
            Self::CancelRequested { actor, reason } => {
                ChangeView::CancelRequested { actor, reason }
            }
            Self::ForceCancelRequested { actor, reason } => {
                ChangeView::ForceCancelRequested { actor, reason }
            }
            Self::AuditFailuresIgnored { count } => {
                ChangeView::AuditFailuresIgnored { count: *count }
            }
            Self::StatementsConfirmedStopped { node_keys, .. } => {
                ChangeView::StatementsConfirmedStopped { node_keys }
            }
            Self::RunProcessLost { run_process_id, .. } => ChangeView::RunProcessLost {
                run_process_id: *run_process_id,
            },
            Self::WarehouseUser { user } => ChangeView::WarehouseUser { user },
            Self::UntaggedStatements { count } => ChangeView::UntaggedStatements { count: *count },
            Self::WarehouseDeadline { at } => ChangeView::WarehouseDeadline { at: *at },
            Self::ClaimsReleased { node_keys } => ChangeView::ClaimsReleased { node_keys },
            Self::RunProcessSignalled {
                signal,
                at,
                grace_seconds,
            } => ChangeView::RunProcessSignalled {
                signal: *signal,
                at: *at,
                grace_seconds: *grace_seconds,
            },
            Self::Finished {
                outcome,
                reason,
                reason_code,
                exit_code,
            } => ChangeView::Finished {
                outcome: *outcome,
                reason,
                reason_code: *reason_code,
                exit_code: *exit_code,
                help: None,
            },
        }
    }
    fn event_type(&self) -> &'static str {
        match self {
            Self::Launched { .. } => "run_launched",
            Self::LaunchFailed { .. } => "run_launch_failed",
            Self::Started => "run_started",
            Self::NodeStarted { .. } => "run_node_started",
            Self::NodeStopping { .. } => dagnet_server::runs::constants::NODE_STOPPING_EVENT,
            Self::NodeFinished { .. } => "run_node_finished",
            Self::Unresponsive => "run_unresponsive",
            Self::Recovered => "run_recovered",
            Self::CancelRequested { .. } => "run_cancel_requested",
            Self::ForceCancelRequested { .. } => "run_force_cancel_requested",
            Self::AuditFailuresIgnored { .. } => "run_audit_failures_ignored",
            Self::StatementsConfirmedStopped { .. } => "run_statements_confirmed_stopped",
            Self::RunProcessLost { .. } => "run_worker_lost",
            Self::WarehouseUser { .. } => "run_warehouse_user",
            Self::UntaggedStatements { .. } => {
                dagnet_server::runs::constants::UNTAGGED_STATEMENTS_EVENT
            }
            Self::WarehouseDeadline { .. } => "run_warehouse_deadline",
            Self::ClaimsReleased { .. } => "run_claims_released",
            Self::RunProcessSignalled { .. } => {
                dagnet_server::runs::constants::RUN_PROCESS_SIGNALLED_EVENT
            }
            Self::Finished { .. } => "run_terminated",
        }
    }
    fn is_progress(&self) -> bool {
        matches!(
            self,
            Self::NodeStarted { .. }
                | Self::NodeStopping { .. }
                | Self::NodeFinished { .. }
                | Self::ClaimsReleased { .. }
                | Self::WarehouseUser { .. }
                | Self::UntaggedStatements { .. }
                | Self::WarehouseDeadline { .. }
        )
    }
    fn stored(payload: &serde_json::Value) -> Result<Option<Self>, ControlError> {
        if payload.is_null() {
            return Ok(None);
        }
        serde_json::from_value::<FakeChangeRequest>(payload["change"].clone())
            .map(|request| Some(request.change))
            .map_err(|error| ControlError::Invalid(error.to_string()))
    }
    fn node_report(self) -> NodeReport {
        (self.node_failure(), Vec::new())
    }
    fn node_failure(self) -> NodeFailure {
        match self {
            Self::NodeFinished {
                error_message,
                phase,
                ..
            } => (error_message, phase),
            _ => (None, None),
        }
    }
    fn node_key(&self) -> Option<&str> {
        match self {
            Self::NodeStarted { node_key }
            | Self::NodeStopping { node_key, .. }
            | Self::NodeFinished { node_key, .. } => Some(node_key),
            _ => None,
        }
    }
    fn finished_node(&self) -> Option<(&str, NodeOutcome)> {
        match self {
            Self::NodeFinished {
                node_key, outcome, ..
            } => Some((node_key, *outcome)),
            _ => None,
        }
    }
    fn node_ended(end: NodeEnd) -> Self {
        Self::NodeFinished {
            node_key: end.node_key,
            outcome: end.outcome,
            error_message: end.error_message,
            phase: end.phase,
            skipped_because_of: end.skipped_because_of,
            error_code: end.error_code,
        }
    }
    fn cancel_requested(actor: String, reason: String) -> Self {
        Self::CancelRequested { actor, reason }
    }
    fn started() -> Self {
        Self::Started
    }
    fn unresponsive() -> Self {
        Self::Unresponsive
    }
    fn recovered() -> Self {
        Self::Recovered
    }
    fn audit_failures_ignored(count: u32) -> Self {
        Self::AuditFailuresIgnored { count }
    }
    fn force_cancel_requested(actor: String, reason: String) -> Self {
        Self::ForceCancelRequested { actor, reason }
    }
    fn statements_confirmed_stopped(
        actor: String,
        from: ConfirmedFrom,
        _: String,
        node_keys: BTreeSet<String>,
    ) -> Self {
        Self::StatementsConfirmedStopped {
            actor,
            from,
            node_keys,
        }
    }
    fn run_ended(outcome: RunOutcome, reason: String, reason_code: Option<RunReasonCode>) -> Self {
        Self::Finished {
            outcome,
            reason,
            reason_code,
            exit_code: None,
        }
    }
}

impl StopEvent for FakeChangeRequest {
    fn cancellation(self) -> Option<(Uuid, (String, String, bool))> {
        match self.change {
            FakeChange::CancelRequested { actor, reason } => {
                Some((self.run_id, (actor, reason, false)))
            }
            FakeChange::ForceCancelRequested { actor, reason } => {
                Some((self.run_id, (actor, reason, true)))
            }
            _ => None,
        }
    }
    fn stopping(self) -> Option<(String, u32)> {
        match self.change {
            FakeChange::NodeStopping {
                node_key,
                grace_seconds,
            } => Some((node_key, grace_seconds)),
            _ => None,
        }
    }
}

impl ChangeRequestFields for FakeChangeRequest {
    type Change = FakeChange;
    fn event_id(&self) -> Uuid {
        self.event_id
    }
    fn run_id(&self) -> Uuid {
        self.run_id
    }
    fn claim_id(&self) -> Option<Uuid> {
        self.claim_id
    }
    fn change(&self) -> &FakeChange {
        &self.change
    }
    fn server_change(
        event_id: Uuid,
        (run_id, claim_id): (Uuid, Option<Uuid>),
        change: FakeChange,
    ) -> Self {
        Self {
            event_id,
            run_id,
            claim_id,
            change,
        }
    }
}

impl RunProcessClaim for FakeClaim {
    type Request = FakeRequest;
    fn claimed(claim_id: Uuid, request: FakeRequest, _: Option<String>) -> Self {
        Self { claim_id, request }
    }
    fn claim_id(&self) -> Uuid {
        self.claim_id
    }
    fn request(&self) -> &FakeRequest {
        &self.request
    }
}

impl FamilyMember for FakeRecord {
    fn run_id(&self) -> Uuid {
        self.run_id
    }
    fn version(&self) -> i64 {
        self.last_event_storage_id
    }
    fn status(&self) -> RunStatus {
        self.status
    }
    fn is_group(&self) -> bool {
        self.request_json.group.is_some()
    }
}

impl RunRecordFields for FakeRecord {
    fn run_id(&self) -> Uuid {
        self.run_id
    }
    fn cancel_requested(&self) -> bool {
        false
    }
    fn set_cancellation(
        &mut self,
        _: Option<chrono::DateTime<chrono::Utc>>,
        _: Option<dagnet_server::runs::models::Cancellation>,
    ) {
    }
    fn kind(&self) -> RunKind {
        RunKind::Adhoc
    }
    fn status(&self) -> RunStatus {
        self.status
    }
    fn parent_run_id(&self) -> Option<Uuid> {
        self.parent_run_id
    }
    fn set_node_counts(&mut self, _: BTreeMap<String, i64>) {}
    fn set_queue(&mut self, queue: dagnet_server::runs::models::RunQueueState) {
        self.queue = Some(queue);
    }
    fn set_waiting_for(&mut self, waits: Vec<dagnet_server::runs::models::NodeWait>) {
        self.waiting_for = waits;
    }
    fn set_run_process_stop(&mut self, stop: Option<dagnet_server::runs::models::RunProcessStop>) {
        self.run_process_stop = stop;
    }
    fn set_not_waited_for(
        &mut self,
        facts: Vec<dagnet_server::group_outcomes::models::NotWaitedFor>,
    ) {
        self.not_waited_for = facts;
    }
    fn set_reason(&mut self, _: Option<RunReasonCode>, _: Option<String>) {}
}

impl dagnet_server::runs::types::ListedNodeFields for FakeNode {
    fn node_key(&self) -> &str {
        &self.node_key
    }
    fn status(&self) -> &str {
        &self.status
    }
    fn rows_affected(&self) -> Option<i64> {
        None
    }
    fn table_rows(&self) -> Option<i64> {
        None
    }
    fn no_change_reason(&self) -> Option<&str> {
        None
    }
    fn skipped_because_of(&self) -> Option<&str> {
        self.skipped_because_of.as_deref()
    }
    fn warning_count(&self) -> i64 {
        0
    }
    fn started_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        None
    }
    fn error_code(&self) -> Option<&str> {
        self.error_code.as_deref()
    }
    fn set_missing_secret(&mut self, _: Option<String>) {}
}

impl dagnet_server::runs::types::ListedRunNodesFields for FakeNodes {
    type Node = FakeNode;
    fn run_id(&self) -> Uuid {
        self.run_id
    }
    fn nodes(&self) -> &[FakeNode] {
        &self.nodes
    }
    fn nodes_mut(&mut self) -> &mut [FakeNode] {
        &mut self.nodes
    }
    fn listed(run_id: Uuid, _: bool, nodes: Vec<FakeNode>) -> Self {
        Self { run_id, nodes }
    }
    fn into_nodes(self) -> Vec<FakeNode> {
        self.nodes
    }
}

pub(crate) const TARGET: &str = "local";
/// The release the fake host runs and publishes its snapshots from.
pub(crate) const FAKE_RELEASE: &str = "0";

/// The `[retry]` policy of a job whose key ends with each suffix, longest suffix first; other jobs have none.
pub(crate) const RETRY_POLICIES: &[(&str, dagnet_server::declarations::models::OnFailure)] = &[
    (
        "_retried_later",
        dagnet_server::declarations::models::OnFailure {
            retries: 1,
            retry_delay_seconds: 900,
        },
    ),
    (
        "_retried_hourly",
        dagnet_server::declarations::models::OnFailure {
            retries: 3,
            retry_delay_seconds: 3600,
        },
    ),
    (
        "_retried_twice",
        dagnet_server::declarations::models::OnFailure {
            retries: 2,
            retry_delay_seconds: 0,
        },
    ),
    (
        "_retried",
        dagnet_server::declarations::models::OnFailure {
            retries: 1,
            retry_delay_seconds: 0,
        },
    ),
];

type Transaction = dagnet_store::store::models::ControlTransaction;

/// Append one event, as SQLBuild's Recall store does: a repeat of the same fact is no change, and a different fact under its ID conflicts.
async fn append(
    transaction: Transaction,
    event: &dagnet_server::events::models::ControlEvent<'_>,
) -> Result<(Transaction, dagnet_server::runs::models::AppendedEvent), ControlError> {
    let digest =
        dagnet_core::digest::main::sha256_hex::sha256_hex(event.payload.to_string().as_bytes());
    let (transaction, inserted) = query(
        transaction,
        "INSERT INTO {prefix}lifecycle_event_log (event_id, schema_version, producer, event_type, \
         occurred_at, received_at, invocation_id, run_id, payload_json, content_digest) \
         VALUES ($1, 1, $2, $3, $4, $4, $5, $6, $7, $8) ON CONFLICT (event_id) DO NOTHING RETURNING storage_id",
        vec![
            Parameter::Text(event.event_id.to_string()),
            Parameter::Text(event.producer.into()),
            Parameter::Text(event.event_type.into()),
            Parameter::Time(event.occurred_at),
            Parameter::Text(event.invocation_id.clone()),
            Parameter::OptionalText(event.run_id.map(|run_id| run_id.to_string())),
            Parameter::Text(event.payload.to_string()),
            Parameter::Text(digest.clone()),
        ],
    )
    .await?;
    let (transaction, same) = query(
        transaction,
        "SELECT storage_id FROM {prefix}lifecycle_event_log WHERE event_id=$1 AND content_digest=$2",
        vec![
            Parameter::Text(event.event_id.to_string()),
            Parameter::Text(digest),
        ],
    )
    .await?;
    let storage_id = same.first().and_then(|row| row["storage_id"].as_i64());
    Ok((
        transaction,
        dagnet_server::runs::models::AppendedEvent {
            inserted: !inserted.is_empty(),
            storage_id,
            conflicting: storage_id.is_none(),
        },
    ))
}

impl dagnet_server::runs::types::RunHost for FakeHost {
    type Request = FakeRequest;
    type Change = FakeChange;
    type ChangeRequest = FakeChangeRequest;
    type Claim = FakeClaim;
    const UNREADABLE_SNAPSHOT: &'static str = "unreadable_snapshot";
    const RUN_RECORD_UNREADABLE: &'static str = "run_record_unreadable";

    async fn release_mismatch(
        transaction: Transaction,
        snapshot_id: Uuid,
    ) -> Result<(Transaction, Option<String>), ControlError> {
        let (transaction, rows) = query(
            transaction,
            "SELECT {prefix}version AS release FROM {prefix}snapshots WHERE snapshot_id=$1",
            vec![Parameter::Id(snapshot_id)],
        )
        .await?;
        let mismatch = rows
            .first()
            .and_then(|row| row["release"].as_str())
            .filter(|release| *release != FAKE_RELEASE)
            .map(|release| {
                format!("this run's snapshot was published by release {release} and the server runs release {FAKE_RELEASE}")
            });
        Ok((transaction, mismatch))
    }
    type Record = FakeRecord;
    const RUN_FIELDS: &'static str = "r.status AS fake_status, r.request_json";
    const LISTED_NODE_KINDS: &'static str = "'node'";
    type RunNodes = FakeNodes;

    fn invocation_tables() -> Vec<&'static str> {
        Vec::new()
    }
    async fn describe_records(
        transaction: Transaction,
        runs: Vec<FakeRecord>,
    ) -> Result<(Transaction, Vec<FakeRecord>), ControlError> {
        Ok((transaction, runs))
    }
    fn describe_events(
        runs: Vec<FakeRecord>,
        _: &[dagnet_server::runs::types::SchedulerEvent],
    ) -> Result<Vec<FakeRecord>, ControlError> {
        Ok(runs)
    }
    type NodeRecord = FakeNode;
    type Definitions = ();
    type Job = ();
    fn group_declaration<'a>(
        request: &'a FakeRequest,
        _: &'a (),
    ) -> Option<&'a dagnet_server::groups::models::JobGroupDefinition<()>> {
        request.group.as_ref()
    }
    type FitCache = ();
    const VERSION_SKIPPED_EVENT: &'static str = "run_version_skipped";
    const MEMBER_NEWER_VERSION_EVENT: &'static str = "run_member_newer_version";

    async fn refit_member(
        transaction: Transaction,
        _: (&FakeRequest, &FakeRequest),
        _: (&dagnet_store::store::types::Row, &mut ()),
    ) -> Result<
        (
            Transaction,
            dagnet_server::runs::models::VersionFit<FakeRequest>,
        ),
        ControlError,
    > {
        Ok((transaction, dagnet_server::runs::models::VersionFit::Own))
    }
    async fn version_policy(
        transaction: Transaction,
        _: &FakeRequest,
    ) -> Result<
        (
            Transaction,
            Option<dagnet_server::groups::models::VersionPolicy>,
        ),
        ControlError,
    > {
        Ok((transaction, None))
    }
    async fn node_inputs(
        transaction: Transaction,
        _: Uuid,
        _: &BTreeSet<String>,
    ) -> Result<(Transaction, BTreeSet<String>), ControlError> {
        Ok((transaction, BTreeSet::new()))
    }
    fn version_skipped(
        _: &FakeRequest,
        _: (Uuid, i64),
        _: &dagnet_server::runs::models::SkippedVersion,
    ) -> (&'static str, serde_json::Value) {
        (Self::VERSION_SKIPPED_EVENT, serde_json::Value::Null)
    }
    fn launch_failed(
        _: &FakeChangeRequest,
        _: Uuid,
        code: &str,
    ) -> (&'static str, serde_json::Value) {
        ("run_launch_failed", serde_json::json!({ "code": code }))
    }
    fn run_failed<'a>(
        transaction: Transaction,
        _: (&'a FakeChangeRequest, RunOutcome),
        _: Option<&'a str>,
    ) -> dagnet_server::runs::types::HookFuture<'a, Transaction> {
        Box::pin(async move { Ok(transaction) })
    }
    async fn failure_policy(
        transaction: Transaction,
        _: Uuid,
        job_key: &str,
        _: bool,
    ) -> Result<(Transaction, dagnet_server::runs::types::FailurePolicy), ControlError> {
        let policy = RETRY_POLICIES
            .iter()
            .find(|(suffix, _)| job_key.ends_with(suffix))
            .map(|(_, policy)| *policy);
        Ok((transaction, Ok(policy)))
    }
    async fn rerun_scope(
        transaction: Transaction,
        _: &FakeRequest,
        nodes: &BTreeSet<String>,
    ) -> Result<(Transaction, NodeScope), ControlError> {
        Ok((transaction, (nodes.clone(), nodes.clone())))
    }
    async fn frozen_rerun(
        _: Transaction,
        _: &dagnet_auth::credentials::models::AuditContext,
        _: &dagnet_server::runs::models::RerunRequest,
    ) -> Result<(Transaction, FakeRequest), ControlError> {
        Err(ControlError::Invalid("the fake host has no reruns".into()))
    }
    async fn frozen_retry(
        transaction: Transaction,
        (source_run_id, retry_id): (Uuid, Uuid),
        (nodes, _): (&BTreeSet<String>, String),
    ) -> Result<(Transaction, FakeRequest), ControlError> {
        let (transaction, rows) = dagnet_store::store::main::query::query(
            transaction,
            "SELECT request_json FROM {prefix}runs WHERE run_id=$1",
            vec![dagnet_store::store::models::Parameter::Id(source_run_id)],
        )
        .await?;
        let row = rows
            .into_iter()
            .next()
            .ok_or_else(|| ControlError::Invalid("the retried run is missing".into()))?;
        let source: FakeRequest = serde_json::from_value(row["request_json"].clone())
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        let request = FakeRequest {
            run_id: retry_id,
            selection: nodes.clone(),
            rerun_of_run_id: Some(source.run_id),
            chain_run_id: Some(source.chain_run_id.unwrap_or(source.run_id)),
            requested_by: dagnet_server::runs::constants::RETRY_ACTOR.into(),
            ..source
        };
        Ok((transaction, request))
    }
    async fn queue_run(
        transaction: Transaction,
        request: &FakeRequest,
    ) -> Result<Transaction, ControlError> {
        dagnet_server::runs::main::lifecycle::queue_members::queue_members::<FakeHost>(
            transaction,
            vec![request],
        )
        .await
    }
    async fn retry_reads(
        _: &dagnet_store::store::models::ControlStore,
        _: &FakeRequest,
        _: &str,
    ) -> Result<(BTreeSet<String>, BTreeSet<String>), ControlError> {
        Ok((BTreeSet::new(), BTreeSet::new()))
    }
    async fn self_retried_nodes(
        _: &dagnet_store::store::models::ControlStore,
        source: &FakeRequest,
        attempted: &BTreeSet<String>,
    ) -> Result<BTreeSet<String>, ControlError> {
        Ok(attempted
            .iter()
            .filter(|key| {
                key.as_str() == "customer_asset"
                    || (source.job_key.as_deref() == Some("chain_retried")
                        && key.as_str() == "orders")
            })
            .cloned()
            .collect())
    }
    async fn blocked_nodes(
        _: &dagnet_store::store::models::ControlStore,
        _: Uuid,
        _: (&BTreeSet<String>, &BTreeSet<String>),
    ) -> Result<BTreeSet<String>, ControlError> {
        Ok(BTreeSet::new())
    }
    async fn authorize_run(
        transaction: Transaction,
        (context, _): (&dagnet_auth::credentials::models::AuditContext, Uuid),
        _: (&FakeRequest, dagnet_server::runs::models::RunAction),
    ) -> Result<(Transaction, dagnet_auth::credentials::models::AuditContext), ControlError> {
        Ok((transaction, context.clone()))
    }
    async fn authorize_runs(
        transaction: Transaction,
        _: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        _: (&[FakeRequest], dagnet_server::runs::models::RunAction),
    ) -> Result<Transaction, ControlError> {
        Ok(transaction)
    }
    async fn authorize_run_cancel(
        transaction: Transaction,
        (context, _): (&dagnet_auth::credentials::models::AuditContext, Uuid),
        _: Uuid,
    ) -> Result<(Transaction, dagnet_auth::credentials::models::AuditContext), ControlError> {
        Ok((transaction, context.clone()))
    }
    async fn authorize_action(
        transaction: Transaction,
        _: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        _: dagnet_server::runs::models::RunAction,
    ) -> Result<Transaction, ControlError> {
        Ok(transaction)
    }
    fn next_attempt(
        latest: &FakeRequest,
        (run_id, attempt): (Uuid, u8),
        (selection, _): NodeScope,
        requested_by: Option<&str>,
    ) -> FakeRequest {
        FakeRequest {
            run_id,
            selection,
            retry: None,
            member_attempt: Some(attempt),
            rerun_of_run_id: Some(latest.run_id),
            requested_by: requested_by.map_or_else(|| latest.requested_by.clone(), str::to_owned),
            ..latest.clone()
        }
    }
    fn widen_retry(
        queued: FakeRequest,
        _: &FakeRequest,
        (_, added): (&BTreeSet<String>, BTreeSet<String>),
    ) -> FakeRequest {
        let mut queued = queued;
        queued.selection.extend(added);
        queued
    }
    fn narrow_retry(
        retry: FakeRequest,
        (selection, _): (BTreeSet<String>, BTreeSet<String>),
    ) -> FakeRequest {
        FakeRequest { selection, ..retry }
    }
    fn member_retry(
        source: &FakeRequest,
        (run_id, attempt): (Uuid, u8),
        (selection, _): (BTreeSet<String>, BTreeSet<String>),
        retry: RunRetry,
    ) -> FakeRequest {
        FakeRequest {
            run_id,
            selection,
            retry: Some(retry),
            member_attempt: Some(attempt),
            rerun_of_run_id: Some(source.run_id),
            requested_by: dagnet_server::runs::constants::RETRY_ACTOR.into(),
            ..source.clone()
        }
    }
    const DEFINITION_DOCUMENTS: &'static [&'static str] = &[];
    async fn decode_definitions(
        _: Uuid,
        _: Vec<dagnet_store::store::types::Row>,
    ) -> Result<(), ControlError> {
        Ok(())
    }
    fn log(_: &str) {}
    async fn definitions(
        transaction: Transaction,
        _: Uuid,
    ) -> Result<(Transaction, ()), ControlError> {
        Ok((transaction, ()))
    }
    fn planned_nodes(_: &FakeRequest) -> dagnet_server::runs::models::PlannedNodes {
        dagnet_server::runs::models::PlannedNodes::Fixed
    }
    const CHECK_KEY_PREFIX: &'static str = "check:";
    fn rewrites_own_history(_: &FakeRequest) -> bool {
        false
    }
    async fn node_materializations(
        transaction: Transaction,
        _: &BTreeMap<Uuid, BTreeSet<String>>,
    ) -> Result<
        (
            Transaction,
            dagnet_server::runs::types::NodeMaterializations,
        ),
        ControlError,
    > {
        Ok((transaction, BTreeMap::new()))
    }
    async fn database_files(
        transaction: Transaction,
        _: &BTreeSet<Uuid>,
    ) -> Result<(Transaction, BTreeMap<Uuid, String>), ControlError> {
        Ok((transaction, BTreeMap::new()))
    }
    async fn append_event(
        transaction: Transaction,
        event: dagnet_server::events::models::ControlEvent<'_>,
    ) -> Result<(Transaction, dagnet_server::runs::models::AppendedEvent), ControlError> {
        append(transaction, &event).await
    }
    async fn append_events<'a>(
        mut transaction: Transaction,
        (_, events): (
            &'a str,
            Vec<dagnet_server::events::models::ControlEvent<'a>>,
        ),
    ) -> Result<(Transaction, Vec<i64>), ControlError> {
        let mut cursors = Vec::with_capacity(events.len());
        for event in &events {
            let appended;
            (transaction, appended) = append(transaction, event).await?;
            cursors.extend(appended.storage_id);
        }
        Ok((transaction, cursors))
    }
    async fn append_events_of_runs(
        mut transaction: Transaction,
        events: Vec<dagnet_server::events::models::ControlEvent<'_>>,
    ) -> Result<(Transaction, Vec<dagnet_server::runs::models::AppendedEvent>), ControlError> {
        let mut appended = Vec::with_capacity(events.len());
        for event in &events {
            let one;
            (transaction, one) = append(transaction, event).await?;
            appended.push(one);
        }
        Ok((transaction, appended))
    }
}

/// A published snapshot at a new location, and one queued plain run of it.
pub(crate) async fn queued_run(store: &ControlStore) -> (Uuid, Uuid) {
    queued_run_at(store, "orders").await
}

pub(crate) async fn queued_run_at(store: &ControlStore, name: &str) -> (Uuid, Uuid) {
    let location_id = create_location(store, name, "tester")
        .await
        .expect("location");
    let snapshot_id = Uuid::now_v7();
    let request = FakeRequest {
        run_id: Uuid::now_v7(),
        snapshot_id,
        location_id,
        target: TARGET.into(),
        selection: BTreeSet::from(["orders".to_owned()]),
        requested_by: "tester".into(),
        priority: 0,
        job_key: None,
        job_concurrency_limits: BTreeMap::new(),
        retry: None,
        stale_reads: Vec::new(),
        group: None,
        parent_run_id: None,
        exclusive: false,
        member_attempt: None,
        rerun_of_run_id: None,
        chain_run_id: None,
        origin: None,
    };
    let run_id = request.run_id;
    let stored = serde_json::to_value(&request).expect("request");
    write(store, move |transaction| async move {
        let now = transaction.now;
        let (transaction, _) = query(
            transaction,
            "INSERT INTO {prefix}snapshots (snapshot_id, location_id, target, generation, git_dirty, \
             environment_hash, {prefix}version, manifest_digest, published_at) \
             VALUES ($1, $2, $3, 1, $4, 'e', '0', 'm', $5)",
            vec![
                Parameter::Id(snapshot_id),
                Parameter::Id(location_id),
                Parameter::Text(TARGET.into()),
                Parameter::Boolean(false),
                Parameter::Time(now),
            ],
        )
        .await?;
        let (transaction, _) = query(
            transaction,
            "INSERT INTO {prefix}current_snapshots (location_id, target, snapshot_id) VALUES ($1, $2, $3)",
            vec![
                Parameter::Id(location_id),
                Parameter::Text(TARGET.into()),
                Parameter::Id(snapshot_id),
            ],
        )
        .await?;
        query(
            transaction,
            "INSERT INTO {prefix}runs (run_id, location_id, target, snapshot_id, kind, origin, root_run_id, \
             requested_by, selection_json, request_json, write_set_digest, status, queued_at, \
             node_counts_json, last_event_storage_id) \
             VALUES ($1, $2, $3, $4, 'adhoc', 'manual', $1, 'tester', $5, $6, 'w', 'queued', $7, $8, 0)",
            vec![
                Parameter::Id(run_id),
                Parameter::Id(location_id),
                Parameter::Text(TARGET.into()),
                Parameter::Id(snapshot_id),
                Parameter::Json(serde_json::json!(["orders"])),
                Parameter::Json(stored),
                Parameter::Time(now),
                Parameter::Json(serde_json::json!({})),
            ],
        )
        .await
    })
    .await
    .expect("seed the queued run");
    (location_id, run_id)
}

/// Microseconds after the run's first event of each of its events, in storage order.
pub(crate) async fn event_offsets(store: &ControlStore, run_id: Uuid) -> Vec<i64> {
    let times = write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT occurred_at FROM {events} WHERE invocation_id=$1 ORDER BY storage_id",
            vec![Parameter::Text(format!("scheduler/{run_id}"))],
        )
        .await
    })
    .await
    .expect("read the run's events")
    .into_iter()
    .map(|row| {
        serde_json::from_value::<chrono::DateTime<chrono::Utc>>(row["occurred_at"].clone())
            .expect("event time")
    })
    .collect::<Vec<_>>();
    times
        .iter()
        .map(|at| (*at - times[0]).num_microseconds().expect("offset"))
        .collect()
}

pub(crate) async fn stored_run(store: &ControlStore, run_id: Uuid) -> serde_json::Value {
    write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT status, worker_instance, ended_at FROM {prefix}runs WHERE run_id=$1",
            vec![Parameter::Id(run_id)],
        )
        .await
    })
    .await
    .expect("read the run")
    .into_iter()
    .next()
    .map(|row| serde_json::to_value(row).expect("row"))
    .expect("the run")
}

/// An asset run of generation 2 of the name `nightly`, as run listings show it; with `queued_on`, it was queued on that generation and moved to 2 before it started.
pub(crate) async fn shown_asset_run(
    store: &ControlStore,
    queued_on: Option<i64>,
) -> AssetRunRecord {
    let location_id = create_location(store, "orders", "test")
        .await
        .expect("location");
    let run_id = Uuid::now_v7();
    let snapshots = [(Uuid::now_v7(), 1_i64), (Uuid::now_v7(), 2)];
    let now = chrono::Utc::now();
    write(store, |mut transaction| async move {
        for (snapshot_id, generation) in snapshots {
            (transaction, _) = query(
                transaction,
                "INSERT INTO {prefix}publications(snapshot_id,location_id,target,name,source,requested_at,completed_at,generation) \
                 VALUES($1,$2,'local','nightly',$5,$3,$3,$4)",
                vec![Parameter::Id(snapshot_id), Parameter::Id(location_id), Parameter::Time(now), Parameter::Integer(generation),
                    Parameter::Json(if generation == 1 { serde_json::json!({}) } else { serde_json::json!({"branch":"reports", "commit":"cafe1234", "dirty":true}) })],
            )
            .await?;
        }
        let moves: Vec<serde_json::Value> = queued_on
            .map(|generation| snapshots[(generation - 1) as usize].0)
            .map(|queued| serde_json::json!({"version": {"run_id": run_id, "queued_snapshot_id": queued, "snapshot_id": snapshots[1].0}}))
            .into_iter()
            .collect();
        for moved in moves {
            (transaction, _) = query(
                transaction,
                "INSERT INTO {prefix}lifecycle_event_log(event_id,schema_version,producer,event_type,occurred_at,received_at,invocation_id,run_id,payload_json,content_digest) \
                 VALUES($1,1,'scheduler',$2,$3,$3,$4,$5,$6,'digest')",
                vec![
                    Parameter::Text(Uuid::now_v7().to_string()),
                    Parameter::Text(<AssetRunHost as RunHost>::MEMBER_NEWER_VERSION_EVENT.into()),
                    Parameter::Time(now),
                    Parameter::Text(format!("scheduler/{run_id}")),
                    Parameter::Text(run_id.to_string()),
                    Parameter::Text(moved.to_string()),
                ],
            )
            .await?;
        }
        let record: AssetRunRecord = serde_json::from_value(serde_json::json!({
            "run_id": run_id, "location_id": location_id, "target": "local", "snapshot_id": snapshots[1].0,
            "job_key": "orders_job", "kind": "job", "origin": "manual", "parent_run_id": null, "root_run_id": run_id,
            "trigger_id": null, "trigger_name": null, "tick_id": null, "rerun_of_run_id": null, "requested_by": "test",
            "requester_name": null, "priority": 0, "status": "queued", "status_reason": null, "queued_at": now,
            "launched_at": null, "started_at": null, "ended_at": null, "cancel_requested_at": null,
            "node_counts_json": {}, "last_event_storage_id": 0
        }))
        .map_err(|error| ControlError::Invalid(error.to_string()))?;
        let (transaction, shown) =
            AssetRunHost::shown_runs(transaction, Uuid::now_v7(), (location_id, "local", BTreeSet::new()), vec![record]).await?;
        Ok((transaction, shown))
    })
    .await
    .expect("show the run")
    .remove(0)
}
