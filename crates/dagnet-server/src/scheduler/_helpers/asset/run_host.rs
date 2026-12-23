//! Asset runs read through the run core; the asset scheduler queues, claims and ends them itself, so every hook that would change one refuses.
use crate::groups::models::{JobGroupDefinition, RunStatus, VersionPolicy};
use crate::runs::models::{
    AppendedEvent, ChangeView, FinishedNodeView, NodeEnd, NodeOutcome, PlannedNodes, QueuedRun,
    RerunRequest, RunAction, RunKind, RunOrigin, RunOutcome, RunReasonCode, RunRetry,
    SkippedVersion, StaleRead, VersionFit,
};
use crate::runs::types::{
    ChangeRequestFields, FailurePolicy, FamilyMember, HookFuture, ListedNodeFields,
    ListedRunNodesFields, NodeFailure, NodeMaterializations, NodeReport, NodeScope, RunChangeKind,
    RunHost, RunRecordFields, RunRequestFields, SchedulerEvent,
};
use crate::scheduler::models::{
    AssetChange, AssetChangeRequest, AssetClaim, AssetNodeRecord, AssetRun, AssetRunHost,
    AssetRunNodes, AssetRunRecord,
};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlStore, ControlTransaction};
use dagnet_store::store::types::Row;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Why a run-core hook that would change an asset run refuses.
const SCHEDULER_OWNS_ASSET_RUNS: &str = "the asset scheduler queues and ends its runs itself";

fn refused<T>() -> Result<T, ControlError> {
    Err(ControlError::Invalid(SCHEDULER_OWNS_ASSET_RUNS.into()))
}

impl RunRequestFields for AssetRun {
    fn pools(&self) -> &BTreeMap<String, crate::declarations::models::PoolSlots> {
        &self.pools
    }
    fn pools_mut(&mut self) -> &mut BTreeMap<String, crate::declarations::models::PoolSlots> {
        &mut self.pools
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
        &self.write_set
    }
    fn target(&self) -> &str {
        &self.target
    }
    fn location_id(&self) -> Uuid {
        self.location_id
    }
    fn job_key(&self) -> Option<&str> {
        Some(&self.job_key)
    }
    fn parent_run_id(&self) -> Option<Uuid> {
        None
    }
    fn member_attempt(&self) -> Option<u8> {
        None
    }
    fn retry(&self) -> Option<RunRetry> {
        None
    }
    fn set_retry(&mut self, _: Option<RunRetry>) {}
    fn set_snapshot_id(&mut self, snapshot_id: Uuid) {
        self.snapshot_id = snapshot_id;
    }
    fn set_selection(&mut self, selection: BTreeSet<String>) {
        self.selection = selection;
    }
    fn set_scope(&mut self, (selection, write_set): NodeScope) {
        self.selection = selection;
        self.write_set = write_set;
    }
    fn requested_by(&self) -> &str {
        crate::scheduler::constants::SCHEDULER_ACTOR
    }
    fn set_requested_by(&mut self, _: String) {}
    fn kind(&self) -> RunKind {
        RunKind::Job
    }
    fn priority(&self) -> i64 {
        0
    }
    fn chain_run_id(&self) -> Option<Uuid> {
        None
    }
    fn rerun_of_run_id(&self) -> Option<Uuid> {
        None
    }
    fn origin(&self) -> RunOrigin {
        if self.tick_id.is_some() {
            RunOrigin::Schedule
        } else {
            RunOrigin::Sensor
        }
    }
    fn stale_reads(&self) -> &[StaleRead] {
        &[]
    }
    fn set_stale_reads(&mut self, _: Vec<StaleRead>) {}
    fn queued_run(&self, pending: usize, stored: serde_json::Value) -> QueuedRun<'_> {
        QueuedRun {
            pending,
            stored,
            ..self.project()
        }
    }
}

/// A node's status as the asset worker reports it, as a node outcome.
const fn node_outcome(status: RunOutcome) -> NodeOutcome {
    match status {
        RunOutcome::Success => NodeOutcome::Success,
        RunOutcome::Warn => NodeOutcome::Warn,
        RunOutcome::Failed => NodeOutcome::Failed,
        RunOutcome::Cancelled => NodeOutcome::Cancelled,
        RunOutcome::Skipped | RunOutcome::Blocked => NodeOutcome::Skipped,
    }
}

impl RunChangeKind for AssetChange {
    fn view(&self) -> ChangeView<'_> {
        match self {
            Self::RunStarted => ChangeView::Started,
            Self::RunFinished {
                outcome,
                reason,
                reason_code,
            } => ChangeView::Finished {
                outcome: outcome.unwrap_or(RunOutcome::Failed),
                reason,
                reason_code: *reason_code,
                exit_code: None,
                help: None,
            },
            Self::NodeFinished { node_key, status } | Self::CheckFinished { node_key, status } => {
                ChangeView::NodeFinished(FinishedNodeView {
                    node_key,
                    outcome: node_outcome(*status),
                    rows_affected: None,
                    table_rows: None,
                    no_change_reason: None,
                    error_code: None,
                    skipped_because_of: None,
                    action: None,
                    warning_count: 0,
                    soft_skip: false,
                })
            }
            Self::Unresponsive => ChangeView::Unresponsive,
            Self::Recovered => ChangeView::Recovered,
            Self::CancelRequested { actor, reason } => {
                ChangeView::CancelRequested { actor, reason }
            }
            Self::ForceCancelRequested { actor, reason } => {
                ChangeView::ForceCancelRequested { actor, reason }
            }
            Self::NodeStopping {
                node_key,
                grace_seconds,
            } => ChangeView::NodeStopping {
                node_key,
                grace_seconds: *grace_seconds,
            },
            Self::AuditFailuresIgnored { count } => {
                ChangeView::AuditFailuresIgnored { count: *count }
            }
            Self::StatementsConfirmedStopped { node_keys } => {
                ChangeView::StatementsConfirmedStopped { node_keys }
            }
            Self::Other => ChangeView::Report,
        }
    }
    fn event_type(&self) -> &'static str {
        match self {
            Self::RunStarted => "run_started",
            Self::RunFinished { .. } => "run_finished",
            Self::NodeFinished { .. } => "node_finished",
            Self::CheckFinished { .. } => "check_finished",
            Self::Unresponsive => "run_unresponsive",
            Self::Recovered => "run_recovered",
            Self::CancelRequested { .. } => crate::runs::constants::CANCEL_REQUESTED_EVENT,
            Self::ForceCancelRequested { .. } => {
                crate::runs::constants::FORCE_CANCEL_REQUESTED_EVENT
            }
            Self::NodeStopping { .. } => "run_node_stopping",
            Self::AuditFailuresIgnored { .. } => "run_audit_failures_ignored",
            Self::StatementsConfirmedStopped { .. } => "run_statements_confirmed_stopped",
            Self::Other => "run_report",
        }
    }
    fn is_progress(&self) -> bool {
        matches!(
            self,
            Self::NodeFinished { .. } | Self::CheckFinished { .. } | Self::NodeStopping { .. }
        )
    }
    fn stored(payload: &serde_json::Value) -> Result<Option<Self>, ControlError> {
        if payload.is_null() {
            return Ok(None);
        }
        serde_json::from_value::<AssetChangeRequest>(payload["change"].clone())
            .map(|request| Some(request.change))
            .map_err(|error| ControlError::Invalid(error.to_string()))
    }
    fn node_report(self) -> NodeReport {
        ((None, None), Vec::new())
    }
    fn node_failure(self) -> NodeFailure {
        (None, None)
    }
    fn node_key(&self) -> Option<&str> {
        match self {
            Self::NodeFinished { node_key, .. }
            | Self::CheckFinished { node_key, .. }
            | Self::NodeStopping { node_key, .. } => Some(node_key),
            _ => None,
        }
    }
    fn finished_node(&self) -> Option<(&str, NodeOutcome)> {
        match self {
            Self::NodeFinished { node_key, status } | Self::CheckFinished { node_key, status } => {
                Some((node_key, node_outcome(*status)))
            }
            _ => None,
        }
    }
    fn node_ended(end: NodeEnd) -> Self {
        let status = match end.outcome {
            NodeOutcome::Success => RunOutcome::Success,
            NodeOutcome::Warn => RunOutcome::Warn,
            NodeOutcome::Failed => RunOutcome::Failed,
            NodeOutcome::Skipped | NodeOutcome::NotRun => RunOutcome::Skipped,
            NodeOutcome::Cancelled => RunOutcome::Cancelled,
        };
        Self::NodeFinished {
            node_key: end.node_key,
            status,
        }
    }
    fn cancel_requested(actor: String, reason: String) -> Self {
        Self::CancelRequested { actor, reason }
    }
    fn started() -> Self {
        Self::RunStarted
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
        _: String,
        _: crate::lost_runs::models::ConfirmedFrom,
        _: String,
        node_keys: BTreeSet<String>,
    ) -> Self {
        Self::StatementsConfirmedStopped { node_keys }
    }
    fn run_ended(outcome: RunOutcome, reason: String, reason_code: Option<RunReasonCode>) -> Self {
        Self::RunFinished {
            outcome: Some(outcome),
            reason,
            reason_code,
        }
    }
}

impl ChangeRequestFields for AssetChangeRequest {
    type Change = AssetChange;
    fn event_id(&self) -> Uuid {
        self.event_id
    }
    fn run_id(&self) -> Uuid {
        self.run_id
    }
    fn claim_id(&self) -> Option<Uuid> {
        self.claim_id
    }
    fn change(&self) -> &AssetChange {
        &self.change
    }
    fn server_change(
        event_id: Uuid,
        (run_id, claim_id): (Uuid, Option<Uuid>),
        change: AssetChange,
    ) -> Self {
        Self {
            run_id,
            event_id,
            claim_id,
            change,
        }
    }
}

impl FamilyMember for AssetRunRecord {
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
        self.kind == RunKind::JobGroup
    }
}

impl RunRecordFields for AssetRunRecord {
    fn run_id(&self) -> Uuid {
        self.run_id
    }
    fn cancel_requested(&self) -> bool {
        self.cancel_requested_at.is_some()
    }
    fn set_cancellation(
        &mut self,
        stopping_until: Option<chrono::DateTime<chrono::Utc>>,
        cancellation: Option<crate::runs::models::Cancellation>,
    ) {
        self.stopping_until = stopping_until;
        if let Some(cancellation) = cancellation {
            self.cancelled_by = Some(cancellation.actor);
            self.canceller_name = cancellation.name;
            self.cancel_reason = Some(cancellation.reason);
            self.cancel_forced = cancellation.forced;
        }
    }
    fn kind(&self) -> RunKind {
        self.kind
    }
    fn status(&self) -> RunStatus {
        self.status
    }
    fn parent_run_id(&self) -> Option<Uuid> {
        self.parent_run_id
    }
    fn set_node_counts(&mut self, counts: BTreeMap<String, i64>) {
        self.node_counts_json = counts;
    }
    fn set_queue(&mut self, queue: crate::runs::models::RunQueueState) {
        self.queue = Some(queue);
    }
    fn set_waiting_for(&mut self, waits: Vec<crate::runs::models::NodeWait>) {
        self.waiting_for = waits;
    }
    fn set_worker_stop(&mut self, stop: Option<crate::runs::models::WorkerStop>) {
        self.worker_stop = stop;
    }
    fn set_not_waited_for(&mut self, facts: Vec<crate::group_outcomes::models::NotWaitedFor>) {
        self.not_waited_for = facts;
    }
    fn set_reason(&mut self, code: Option<RunReasonCode>, _: Option<String>) {
        self.reason_code = code;
    }
}

impl ListedNodeFields for AssetNodeRecord {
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
        self.warning_count
    }
    fn started_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        self.started_at
    }
    fn error_code(&self) -> Option<&str> {
        self.error_code.as_deref()
    }
    fn set_missing_secret(&mut self, message: Option<String>) {
        self.missing_secret = message;
    }
}

impl ListedRunNodesFields for AssetRunNodes {
    type Node = AssetNodeRecord;
    fn run_id(&self) -> Uuid {
        self.run_id
    }
    fn nodes(&self) -> &[AssetNodeRecord] {
        &self.nodes
    }
    fn nodes_mut(&mut self) -> &mut [AssetNodeRecord] {
        &mut self.nodes
    }
    fn listed(run_id: Uuid, full: bool, nodes: Vec<AssetNodeRecord>) -> Self {
        Self {
            run_id,
            full,
            nodes,
        }
    }
    fn into_nodes(self) -> Vec<AssetNodeRecord> {
        self.nodes
    }
}

impl RunHost for AssetRunHost {
    type Request = AssetRun;
    type Change = AssetChange;
    type ChangeRequest = AssetChangeRequest;
    type Claim = AssetClaim;
    const UNREADABLE_SNAPSHOT: &'static str = "unreadable_snapshot";
    const RUN_RECORD_UNREADABLE: &'static str = "run_record_unreadable";

    async fn release_mismatch(
        transaction: ControlTransaction,
        _: Uuid,
    ) -> Result<(ControlTransaction, Option<String>), ControlError> {
        Ok((transaction, None))
    }
    type Record = AssetRunRecord;
    const RUN_FIELDS: &'static str = "r.selection_json AS selection";
    type RunNodes = AssetRunNodes;

    fn invocation_tables() -> Vec<&'static str> {
        Vec::new()
    }
    async fn describe_records(
        transaction: ControlTransaction,
        runs: Vec<AssetRunRecord>,
    ) -> Result<(ControlTransaction, Vec<AssetRunRecord>), ControlError> {
        Ok((transaction, runs))
    }
    fn describe_events(
        runs: Vec<AssetRunRecord>,
        _: &[SchedulerEvent],
    ) -> Result<Vec<AssetRunRecord>, ControlError> {
        Ok(runs)
    }
    type NodeRecord = AssetNodeRecord;
    type Definitions = ();
    type Job = ();
    fn group_declaration<'a>(_: &'a AssetRun, _: &'a ()) -> Option<&'a JobGroupDefinition<()>> {
        None
    }
    type FitCache = ();
    const VERSION_SKIPPED_EVENT: &'static str = "run_version_skipped";
    const MEMBER_NEWER_VERSION_EVENT: &'static str = "run_member_newer_version";

    async fn refit_member(
        transaction: ControlTransaction,
        _: (&AssetRun, &AssetRun),
        _: (&Row, &mut ()),
    ) -> Result<(ControlTransaction, VersionFit<AssetRun>), ControlError> {
        Ok((transaction, VersionFit::Own))
    }
    async fn version_policy(
        transaction: ControlTransaction,
        _: &AssetRun,
    ) -> Result<(ControlTransaction, Option<VersionPolicy>), ControlError> {
        Ok((transaction, None))
    }
    async fn node_inputs(
        transaction: ControlTransaction,
        _: Uuid,
        _: &BTreeSet<String>,
    ) -> Result<(ControlTransaction, BTreeSet<String>), ControlError> {
        Ok((transaction, BTreeSet::new()))
    }
    fn version_skipped(
        _: &AssetRun,
        _: (Uuid, i64),
        _: &SkippedVersion,
    ) -> (&'static str, serde_json::Value) {
        (Self::VERSION_SKIPPED_EVENT, serde_json::Value::Null)
    }
    fn launch_failed(
        _: &AssetChangeRequest,
        _: Uuid,
        code: &str,
    ) -> (&'static str, serde_json::Value) {
        ("run_launch_failed", serde_json::json!({ "code": code }))
    }
    fn run_failed<'a>(
        transaction: ControlTransaction,
        _: (&'a AssetChangeRequest, RunOutcome),
        _: Option<&'a str>,
    ) -> HookFuture<'a, ControlTransaction> {
        Box::pin(async move { Ok(transaction) })
    }
    async fn failure_policy(
        transaction: ControlTransaction,
        _: Uuid,
        _: &str,
        _: bool,
    ) -> Result<(ControlTransaction, FailurePolicy), ControlError> {
        Ok((transaction, Ok(None)))
    }
    async fn rerun_scope(
        _: ControlTransaction,
        _: &AssetRun,
        _: &BTreeSet<String>,
    ) -> Result<(ControlTransaction, NodeScope), ControlError> {
        refused()
    }
    async fn frozen_rerun(
        _: ControlTransaction,
        _: &AuditContext,
        _: &RerunRequest,
    ) -> Result<(ControlTransaction, AssetRun), ControlError> {
        refused()
    }
    async fn frozen_retry(
        _: ControlTransaction,
        _: (Uuid, Uuid),
        _: (&BTreeSet<String>, String),
    ) -> Result<(ControlTransaction, AssetRun), ControlError> {
        refused()
    }
    async fn queue_run(
        _: ControlTransaction,
        _: &AssetRun,
    ) -> Result<ControlTransaction, ControlError> {
        refused()
    }
    async fn retry_reads(
        _: &ControlStore,
        _: &AssetRun,
        _: &str,
    ) -> Result<(BTreeSet<String>, BTreeSet<String>), ControlError> {
        Ok((BTreeSet::new(), BTreeSet::new()))
    }
    async fn blocked_nodes(
        _: &ControlStore,
        _: Uuid,
        _: (&BTreeSet<String>, &BTreeSet<String>),
    ) -> Result<BTreeSet<String>, ControlError> {
        Ok(BTreeSet::new())
    }
    async fn authorize_run(
        _: ControlTransaction,
        _: (&AuditContext, Uuid),
        _: (&AssetRun, RunAction),
    ) -> Result<(ControlTransaction, AuditContext), ControlError> {
        refused()
    }
    async fn authorize_runs(
        _: ControlTransaction,
        _: (&AuditContext, Uuid),
        _: (&[AssetRun], RunAction),
    ) -> Result<ControlTransaction, ControlError> {
        refused()
    }
    async fn authorize_run_cancel(
        _: ControlTransaction,
        _: (&AuditContext, Uuid),
        _: Uuid,
    ) -> Result<(ControlTransaction, AuditContext), ControlError> {
        refused()
    }
    async fn authorize_action(
        _: ControlTransaction,
        _: (&AuditContext, Uuid),
        _: RunAction,
    ) -> Result<ControlTransaction, ControlError> {
        refused()
    }
    fn next_attempt(
        latest: &AssetRun,
        (run_id, _): (Uuid, u8),
        scope: NodeScope,
        _: Option<&str>,
    ) -> AssetRun {
        let mut next = AssetRun {
            run_id,
            ..latest.clone()
        };
        next.set_scope(scope);
        next
    }
    fn widen_retry(
        queued: AssetRun,
        _: &AssetRun,
        (_, added): (&BTreeSet<String>, BTreeSet<String>),
    ) -> AssetRun {
        let mut queued = queued;
        queued.selection.extend(added);
        queued
    }
    fn narrow_retry(retry: AssetRun, scope: NodeScope) -> AssetRun {
        let mut retry = retry;
        retry.set_scope(scope);
        retry
    }
    fn member_retry(
        source: &AssetRun,
        (run_id, _): (Uuid, u8),
        scope: (BTreeSet<String>, BTreeSet<String>),
        _: RunRetry,
    ) -> AssetRun {
        let mut retry = AssetRun {
            run_id,
            ..source.clone()
        };
        retry.set_scope(scope);
        retry
    }
    const DEFINITION_DOCUMENTS: &'static [&'static str] = &[];
    async fn decode_definitions(_: Uuid, _: Vec<Row>) -> Result<(), ControlError> {
        Ok(())
    }
    fn log(line: &str) {
        <crate::scheduler::models::AssetScheduler as crate::scheduler::types::SchedulerHost>::log(
            line,
        );
    }
    async fn definitions(
        transaction: ControlTransaction,
        _: Uuid,
    ) -> Result<(ControlTransaction, ()), ControlError> {
        Ok((transaction, ()))
    }
    fn planned_nodes(_: &AssetRun) -> PlannedNodes {
        PlannedNodes::Fixed
    }
    const CHECK_KEY_PREFIX: &'static str = "check:";
    fn rewrites_own_history(_: &AssetRun) -> bool {
        false
    }
    async fn node_materializations(
        transaction: ControlTransaction,
        _: &BTreeMap<Uuid, BTreeSet<String>>,
    ) -> Result<(ControlTransaction, NodeMaterializations), ControlError> {
        Ok((transaction, BTreeMap::new()))
    }
    async fn database_files(
        transaction: ControlTransaction,
        _: &BTreeSet<Uuid>,
    ) -> Result<(ControlTransaction, BTreeMap<Uuid, String>), ControlError> {
        Ok((transaction, BTreeMap::new()))
    }
    async fn append_event(
        _: ControlTransaction,
        _: crate::events::models::ControlEvent<'_>,
    ) -> Result<(ControlTransaction, AppendedEvent), ControlError> {
        refused()
    }
    async fn append_events<'a>(
        _: ControlTransaction,
        _: (&'a str, Vec<crate::events::models::ControlEvent<'a>>),
    ) -> Result<(ControlTransaction, Vec<i64>), ControlError> {
        refused()
    }
    async fn append_events_of_runs(
        _: ControlTransaction,
        _: Vec<crate::events::models::ControlEvent<'_>>,
    ) -> Result<(ControlTransaction, Vec<AppendedEvent>), ControlError> {
        refused()
    }
}

impl crate::runs::types::RunReadHost for AssetRunHost {
    async fn shown_runs(
        transaction: ControlTransaction,
        _: Uuid,
        _: (Uuid, &str, BTreeSet<String>),
        runs: Vec<AssetRunRecord>,
    ) -> Result<(ControlTransaction, Vec<AssetRunRecord>), ControlError> {
        Ok((transaction, runs))
    }

    async fn run_edges(
        transaction: ControlTransaction,
        run_id: Uuid,
    ) -> Result<(ControlTransaction, Vec<crate::runs::models::RunEdgeRecord>), ControlError> {
        let (transaction, rows) = dagnet_store::store::main::query::query(
            transaction,
            "SELECT DISTINCT rn.node_key, d.body FROM {prefix}run_nodes rn JOIN {prefix}runs r ON r.run_id=rn.run_id \
             JOIN {prefix}snapshot_nodes n ON n.snapshot_id=r.snapshot_id AND n.node_key=rn.node_key \
             JOIN {prefix}node_definitions d ON d.node_hash=n.node_hash \
             WHERE r.run_id=$1 OR r.parent_run_id=$1",
            vec![dagnet_store::store::models::Parameter::Id(run_id)],
        )
        .await?;
        let mut reads: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for row in &rows {
            let key = row["node_key"].as_str().unwrap_or_default().to_owned();
            let body: serde_json::Value = serde_json::from_slice(
                &dagnet_store::store::main::decompress::decompress(&row["body"])?,
            )
            .map_err(|error| ControlError::Schema(format!("stored node {key}: {error}")))?;
            let upstream: Vec<String> = body["definition"]["depends_on"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_owned)
                .collect();
            reads.insert(key, upstream);
        }
        let edges: BTreeSet<crate::runs::models::RunEdgeRecord> = reads
            .iter()
            .flat_map(|(to, upstream)| edges_into(to, upstream, &reads))
            .collect();
        Ok((transaction, edges.into_iter().collect()))
    }
}

/// The edges into node `to` from each of its `upstream` nodes the run also holds.
fn edges_into(
    to: &str,
    upstream: &[String],
    held: &BTreeMap<String, Vec<String>>,
) -> Vec<crate::runs::models::RunEdgeRecord> {
    upstream
        .iter()
        .filter(|from| held.contains_key(from.as_str()))
        .map(|from| crate::runs::models::RunEdgeRecord {
            from: from.clone(),
            to: to.to_owned(),
        })
        .collect()
}
