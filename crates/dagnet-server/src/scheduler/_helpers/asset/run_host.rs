//! Asset runs go through the run core: a person reads, cancels and reruns them there, and the asset scheduler queues, claims and ends them itself.
use crate::access::models::Action;
use crate::api::models::DefaultRole;
use crate::declarations::models::{AssetDefinitions, JobDefinition};
use crate::groups::models::{JobGroupDefinition, RunStatus, VersionPolicy};
use crate::runs::models::{
    AppendedEvent, ChangeView, FinishedNodeView, NodeEnd, NodeOutcome, PlannedNodes, QueuedRun,
    RerunRequest, RunAction, RunKind, RunOrigin, RunOutcome, RunReasonCode, RunRetry,
    SkippedVersion, StaleRead, VersionFit,
};
use crate::runs::types::RunPermission;
use crate::runs::types::{
    ChangeRequestFields, FailurePolicy, FamilyMember, HookFuture, ListedNodeFields,
    ListedRunNodesFields, NodeFailure, NodeMaterializations, NodeReport, NodeScope, RunChangeKind,
    RunHost, RunRecordFields, RunRequestFields, SchedulerEvent,
};
use crate::scheduler::_helpers::asset::changes::{authorize_asset_run, freeze_rerun, rerun_writes};
use crate::scheduler::_helpers::asset::events::append;
use crate::scheduler::_helpers::asset::generations::with_generations;
use crate::scheduler::_helpers::asset::manual::{asset_nodes, selected_resources};
use crate::scheduler::models::{
    AssetChange, AssetChangeRequest, AssetClaim, AssetNodeRecord, AssetRun, AssetRunEvent,
    AssetRunHost, AssetRunNodes, AssetRunOutput, AssetRunRecord,
};
use crate::snapshots::main::read_snapshot_documents::read_snapshot_documents;
use dagnet_auth::access::main::decisions::authorize_person::authorize_person;
use dagnet_auth::access::models::PermissionScope;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, ControlTransaction, Parameter};
use dagnet_store::store::types::Row;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Why a run-core hook that would change an asset run refuses.
const SCHEDULER_OWNS_ASSET_RUNS: &str = "the asset scheduler queues and ends its runs itself";

/// The most ending events one output read gathers.
const OUTPUT_EVENTS: u32 = 1000;

fn refused<T>() -> Result<T, ControlError> {
    Err(ControlError::Invalid(SCHEDULER_OWNS_ASSET_RUNS.into()))
}

impl RunRequestFields for AssetRun {
    fn job_concurrency_limits(
        &self,
    ) -> &BTreeMap<String, crate::declarations::models::JobConcurrencySlots> {
        &self.job_concurrency_limits
    }
    fn job_concurrency_limits_mut(
        &mut self,
    ) -> &mut BTreeMap<String, crate::declarations::models::JobConcurrencySlots> {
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
    fn set_scope(&mut self, (selection, write_set): NodeScope) {
        self.selection = selection;
        self.write_set = write_set;
    }
    fn requested_by(&self) -> &str {
        self.requested_by
            .as_deref()
            .unwrap_or(crate::scheduler::constants::SCHEDULER_ACTOR)
    }
    fn set_requested_by(&mut self, requested_by: String) {
        self.requested_by = Some(requested_by);
    }
    fn kind(&self) -> RunKind {
        self.kind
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
        if self.rerun_of_run_id.is_some() {
            RunOrigin::Rerun
        } else if self.requested_by.is_some() {
            RunOrigin::Manual
        } else if self.tick_id.is_some() {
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

impl crate::runs::types::RerunExecution for AssetRun {
    fn job_key(&self) -> Option<&str> {
        Some(&self.job_key)
    }
}

/// Run events as the asset event log stores them; each must name its run.
fn run_events(
    events: Vec<crate::events::models::ControlEvent<'_>>,
) -> Result<Vec<crate::scheduler::_helpers::asset::events::AssetEvent<'_>>, ControlError> {
    events
        .into_iter()
        .map(|event| {
            let run = event
                .run_id
                .ok_or_else(|| ControlError::Invalid("an asset run event names no run".into()))?;
            Ok(((run, event.event_id), event.event_type, event.payload))
        })
        .collect()
}

/// A node's status as the asset run process reports it, as a node outcome.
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
            Self::StepStarted { .. } | Self::StepFinished { .. } => ChangeView::Report,
            Self::NodeStarted { node_key } => ChangeView::NodeStarted { node_key },
            Self::CheckStarted { node_key } => ChangeView::CheckStarted { node_key },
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
            Self::StepStarted { .. } => "step_started",
            Self::StepFinished { .. } => "step_finished",
            Self::NodeStarted { .. } => "node_started",
            Self::CheckStarted { .. } => "check_started",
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
            Self::NodeStarted { .. }
                | Self::CheckStarted { .. }
                | Self::NodeFinished { .. }
                | Self::CheckFinished { .. }
                | Self::NodeStopping { .. }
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
            Self::NodeStarted { node_key }
            | Self::CheckStarted { node_key }
            | Self::NodeFinished { node_key, .. }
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
        crate::runs::models::CancellationFields {
            stopping_until: &mut self.stopping_until,
            cancelled_by: &mut self.cancelled_by,
            canceller_name: &mut self.canceller_name,
            cancel_reason: &mut self.cancel_reason,
            cancel_forced: &mut self.cancel_forced,
        }
        .project(stopping_until, cancellation);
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
    fn set_run_process_stop(&mut self, stop: Option<crate::runs::models::RunProcessStop>) {
        self.run_process_stop = stop;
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
    /// A job's checks are its nodes too: a failed check fails the run, so its row, error and output are shown.
    const LISTED_NODE_KINDS: &'static str = "'node','check'";
    const DEFAULT_SNAPSHOT_NAME: Option<&'static str> =
        Some(dagnet_store::snapshots::constants::DEFAULT);
    type RunNodes = AssetRunNodes;

    fn invocation_tables() -> Vec<&'static str> {
        Vec::new()
    }
    async fn describe_records(
        transaction: ControlTransaction,
        runs: Vec<AssetRunRecord>,
    ) -> Result<(ControlTransaction, Vec<AssetRunRecord>), ControlError> {
        with_generations(transaction, runs).await
    }
    fn describe_events(
        mut runs: Vec<AssetRunRecord>,
        events: &[SchedulerEvent],
    ) -> Result<Vec<AssetRunRecord>, ControlError> {
        let mut skipped: BTreeMap<Uuid, BTreeSet<SkippedVersion>> = BTreeMap::new();
        for (kind, run, payload) in events {
            if kind == Self::VERSION_SKIPPED_EVENT
                && let Ok(skip) = crate::runs::main::groups::recorded_skip::recorded_skip(payload)
            {
                skipped.entry(*run).or_default().insert(skip);
            }
        }
        for run in &mut runs {
            if run.kind == RunKind::JobGroup
                && let Some(versions) = skipped.remove(&run.run_id)
            {
                run.skipped_versions = versions.into_iter().collect();
            }
        }
        Ok(runs)
    }
    type NodeRecord = AssetNodeRecord;
    type Definitions = AssetDefinitions;
    type Job = JobDefinition<serde_json::Value>;
    fn group_declaration<'a>(
        request: &'a AssetRun,
        definitions: &'a AssetDefinitions,
    ) -> Option<&'a JobGroupDefinition<JobDefinition<serde_json::Value>>> {
        (request.kind == RunKind::JobGroup)
            .then(|| definitions.job_groups.get(&request.job_key))
            .flatten()
    }
    type FitCache = Option<(AssetDefinitions, Option<Uuid>)>;
    const VERSION_SKIPPED_EVENT: &'static str = "run_version_skipped";
    const MEMBER_NEWER_VERSION_EVENT: &'static str = "run_member_newer_version";

    /// Keep checkout-local results together by following the first claim, even if its worker failed to start.
    async fn refit_member(
        mut transaction: ControlTransaction,
        (parent, member): (&AssetRun, &AssetRun),
        (version, cache): (&Row, &mut Self::FitCache),
    ) -> Result<(ControlTransaction, VersionFit<AssetRun>), ControlError> {
        let snapshot_id: Uuid = serde_json::from_value(version["snapshot_id"].clone())
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        if snapshot_id == member.snapshot_id {
            return Ok((transaction, VersionFit::Own));
        }
        let (queued, chosen) = if let Some(known) = cache {
            known
        } else {
            let (tx, rows) = query(
                transaction,
                "SELECT r.snapshot_id FROM {prefix}runs r LEFT JOIN {events} e \
                 ON e.invocation_id='scheduler/' || CAST(r.run_id AS TEXT) AND e.event_type=$2 \
                 WHERE r.parent_run_id=$1 AND (e.storage_id IS NOT NULL OR r.started_at IS NOT NULL) \
                 ORDER BY e.storage_id NULLS FIRST, r.run_id LIMIT 1",
                vec![Parameter::Id(parent.run_id), Parameter::Text(crate::runs::constants::RUN_CLAIMED_EVENT.into())],
            )
            .await?;
            let chosen = rows
                .first()
                .map(|row| serde_json::from_value(row["snapshot_id"].clone()))
                .transpose()
                .map_err(|error| ControlError::Invalid(error.to_string()))?;
            let queued;
            (transaction, queued) = Self::definitions(tx, parent.snapshot_id).await?;
            cache.insert((queued, chosen))
        };
        if chosen.is_some_and(|id| id != snapshot_id) {
            return Ok((
                transaction,
                VersionFit::Skipped(
                    if member.member_attempt.unwrap_or(1) > 1 {
                        "group_retry"
                    } else {
                        "group_started"
                    },
                    "The group started on another checkout.".into(),
                ),
            ));
        }
        let (transaction, definitions) = Self::definitions(transaction, snapshot_id).await?;
        let job = definitions
            .job_groups
            .get(&parent.job_key)
            .filter(|group| group.jobs.contains_key(&member.job_key))
            .and(definitions.jobs.get(&member.job_key));
        let Some(job) = job else {
            return Ok((
                transaction,
                VersionFit::Skipped(
                    "member_removed",
                    format!("It no longer has {} in {}.", member.job_key, parent.job_key),
                ),
            ));
        };
        let removed: Vec<&str> = member
            .selection
            .iter()
            .filter(|key| !job.selection.contains(*key))
            .map(String::as_str)
            .collect();
        if !removed.is_empty() {
            return Ok((
                transaction,
                VersionFit::Skipped(
                    "selection_removed",
                    format!("It removes {} from {}.", removed.join(", "), member.job_key),
                ),
            ));
        }
        let group = &definitions.job_groups[&parent.job_key];
        if queued
            .job_groups
            .get(&parent.job_key)
            .is_none_or(|old| old.jobs != group.jobs)
        {
            return Ok((
                transaction,
                VersionFit::Skipped(
                    "group_changed",
                    "It changes the group's members or their order.".into(),
                ),
            ));
        }
        for name in group.jobs.keys() {
            if let Some((old, new)) = queued.jobs.get(name).zip(definitions.jobs.get(name))
                && old
                    .selection
                    .intersection(&parent.selection)
                    .all(|key| new.selection.contains(key))
            {
                continue;
            }
            return Ok((
                transaction,
                VersionFit::Skipped(
                    "selection_removed",
                    format!("It no longer serves the selection of {name}."),
                ),
            ));
        }
        let queued_job: &BTreeSet<String> = queued
            .jobs
            .get(&member.job_key)
            .map_or(&member.selection, |queued_job| &queued_job.selection);
        let added: BTreeSet<String> = job
            .selection
            .difference(queued_job)
            .filter(|key| parent.selection.contains(*key))
            .cloned()
            .collect();
        let mut fitted = AssetRun {
            snapshot_id,
            settings: if member.no_job_settings {
                Default::default()
            } else {
                job.settings.clone()
            },
            job_concurrency_limits: job.job_concurrency_limits.clone(),
            ..member.clone()
        };
        fitted.write_set = added
            .iter()
            .filter(|key| key.starts_with("asset:"))
            .chain(&member.write_set)
            .cloned()
            .collect();
        fitted.selection = member.selection.union(&added).cloned().collect();
        let (transaction, nodes) = asset_nodes(transaction, snapshot_id).await?;
        let (transaction, resolved) = super::resources::fit(
            transaction,
            parent,
            (snapshot_id, &group.job.settings),
            (
                &parent.selection,
                selected_resources(nodes, &parent.selection),
            ),
        )
        .await?;
        let Ok(mut requests) = resolved else {
            return Ok((
                transaction,
                VersionFit::Skipped(
                    "resources_unsupported",
                    "requires resource placement".into(),
                ),
            ));
        };
        requests.retain(|k, _| fitted.selection.contains(k));
        fitted.resolved_resources = requests;
        Ok((transaction, VersionFit::Serves(Box::new(fitted))))
    }
    async fn start_on_newest(
        transaction: ControlTransaction,
        request: &AssetRun,
    ) -> Result<(ControlTransaction, crate::runs::types::NewerStart<AssetRun>), ControlError> {
        crate::scheduler::_helpers::asset::named::named_on_newest(transaction, request).await
    }
    async fn version_policy(
        transaction: ControlTransaction,
        group: &AssetRun,
    ) -> Result<(ControlTransaction, Option<VersionPolicy>), ControlError> {
        if group.kind != RunKind::JobGroup {
            return Ok((transaction, None));
        }
        let (transaction, definitions) = Self::definitions(transaction, group.snapshot_id).await?;
        let policy = definitions.job_groups.get(&group.job_key).map(|declared| {
            if declared.pin_version {
                VersionPolicy::Pinned
            } else {
                VersionPolicy::Newest
            }
        });
        Ok((transaction, policy))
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
        snapshot_id: Uuid,
        job_key: &str,
        groups: bool,
    ) -> Result<(ControlTransaction, FailurePolicy), ControlError> {
        if !groups {
            return Ok((transaction, Ok(None)));
        }
        let (transaction, definitions) = Self::definitions(transaction, snapshot_id).await?;
        let policy = definitions
            .job_groups
            .get(job_key)
            .and_then(|group| group.job.on_failure);
        Ok((transaction, Ok(policy)))
    }
    async fn rerun_scope(
        transaction: ControlTransaction,
        source: &AssetRun,
        nodes: &BTreeSet<String>,
    ) -> Result<(ControlTransaction, NodeScope), ControlError> {
        Ok((transaction, (nodes.clone(), rerun_writes(source, nodes))))
    }
    async fn frozen_rerun(
        transaction: ControlTransaction,
        context: &AuditContext,
        rerun: &RerunRequest,
    ) -> Result<(ControlTransaction, AssetRun), ControlError> {
        let (transaction, (_, frozen)) = freeze_rerun(transaction, (context, None), rerun).await?;
        Ok((transaction, frozen))
    }
    async fn frozen_retry(
        _: ControlTransaction,
        _: (Uuid, Uuid),
        _: (&BTreeSet<String>, String),
    ) -> Result<(ControlTransaction, AssetRun), ControlError> {
        refused()
    }
    async fn queue_run(
        transaction: ControlTransaction,
        request: &AssetRun,
    ) -> Result<ControlTransaction, ControlError> {
        request.enqueue(transaction).await
    }
    async fn queue_group_retry(
        transaction: ControlTransaction,
        request: &AssetRun,
    ) -> Result<(ControlTransaction, Option<String>), ControlError> {
        request.try_enqueue(transaction).await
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
        transaction: ControlTransaction,
        credentials: (&AuditContext, Uuid),
        (run, action): (&AssetRun, RunAction),
    ) -> Result<(ControlTransaction, AuditContext), ControlError> {
        authorize_asset_run(transaction, credentials, (run, Action::for_run(action))).await
    }
    async fn authorize_runs(
        mut transaction: ControlTransaction,
        credentials: (&AuditContext, Uuid),
        (runs, action): (&[AssetRun], RunAction),
    ) -> Result<ControlTransaction, ControlError> {
        for run in runs {
            (transaction, _) =
                authorize_asset_run(transaction, credentials, (run, Action::for_run(action)))
                    .await?;
        }
        Ok(transaction)
    }
    async fn authorize_action(
        transaction: ControlTransaction,
        credentials: (&AuditContext, Uuid),
        action: RunAction,
    ) -> Result<ControlTransaction, ControlError> {
        let (transaction, _) = authorize_person(
            transaction,
            credentials,
            &PermissionScope::action(Action::for_run(action), None),
            DefaultRole::None,
        )
        .await?;
        Ok(transaction)
    }
    fn next_attempt(
        latest: &AssetRun,
        (run_id, attempt): (Uuid, u8),
        scope: NodeScope,
        requested_by: Option<&str>,
    ) -> AssetRun {
        let mut next = AssetRun {
            run_id,
            member_attempt: Some(attempt),
            rerun_of_run_id: Some(latest.run_id),
            chain_run_id: Some(latest.chain_run_id.unwrap_or(latest.run_id)),
            requested_by: requested_by
                .map(str::to_owned)
                .or_else(|| latest.requested_by.clone()),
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
        (run_id, attempt): (Uuid, u8),
        scope: (BTreeSet<String>, BTreeSet<String>),
        _: RunRetry,
    ) -> AssetRun {
        let mut retry = AssetRun {
            run_id,
            member_attempt: source.parent_run_id.map(|_| attempt),
            rerun_of_run_id: Some(source.run_id),
            chain_run_id: Some(source.chain_run_id.unwrap_or(source.run_id)),
            ..source.clone()
        };
        retry.set_scope(scope);
        retry
    }
    const DEFINITION_DOCUMENTS: &'static [&'static str] =
        &[crate::scheduler::constants::DEFINITIONS_DOCUMENT];
    /// A snapshot published before groups ran has no `definitions` document, so it declares none.
    async fn decode_definitions(_: Uuid, rows: Vec<Row>) -> Result<AssetDefinitions, ControlError> {
        let Some(row) = rows
            .iter()
            .find(|row| row["kind"] == crate::scheduler::constants::DEFINITIONS_DOCUMENT)
        else {
            return Ok(AssetDefinitions::default());
        };
        serde_json::from_slice(&dagnet_store::store::main::decompress::decompress(
            &row["body"],
        )?)
        .map_err(|error| ControlError::Invalid(error.to_string()))
    }
    fn log(line: &str) {
        <crate::scheduler::models::AssetScheduler as crate::scheduler::types::SchedulerHost>::log(
            line,
        );
    }
    async fn definitions(
        transaction: ControlTransaction,
        snapshot_id: Uuid,
    ) -> Result<(ControlTransaction, AssetDefinitions), ControlError> {
        let (transaction, mut documents) =
            read_snapshot_documents(transaction, snapshot_id, Some(Self::DEFINITION_DOCUMENTS))
                .await?;
        let definitions = documents
            .remove(crate::scheduler::constants::DEFINITIONS_DOCUMENT)
            .map(serde_json::from_value)
            .transpose()
            .map_err(|error| ControlError::Invalid(error.to_string()))?
            .unwrap_or_default();
        Ok((transaction, definitions))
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
    /// The asset event log marks the run changed itself when the event is new, so the outcome never asks for it again.
    async fn append_event(
        transaction: ControlTransaction,
        event: crate::events::models::ControlEvent<'_>,
    ) -> Result<(ControlTransaction, AppendedEvent), ControlError> {
        let run = event
            .run_id
            .ok_or_else(|| ControlError::Invalid("an asset run event names no run".into()))?;
        let (transaction, cursors) = append(
            transaction,
            vec![((run, event.event_id), event.event_type, event.payload)],
        )
        .await?;
        Ok((
            transaction,
            AppendedEvent {
                inserted: false,
                storage_id: cursors.first().copied(),
                conflicting: false,
            },
        ))
    }
    async fn append_events<'a>(
        transaction: ControlTransaction,
        (_, events): (&'a str, Vec<crate::events::models::ControlEvent<'a>>),
    ) -> Result<(ControlTransaction, Vec<i64>), ControlError> {
        append(transaction, run_events(events)?).await
    }
    /// As `append_event`, for events of several runs at once.
    async fn append_events_of_runs(
        transaction: ControlTransaction,
        events: Vec<crate::events::models::ControlEvent<'_>>,
    ) -> Result<(ControlTransaction, Vec<AppendedEvent>), ControlError> {
        let (transaction, cursors) = append(transaction, run_events(events)?).await?;
        let appended: Vec<AppendedEvent> = cursors
            .into_iter()
            .map(|cursor| AppendedEvent {
                inserted: false,
                storage_id: Some(cursor),
                conflicting: false,
            })
            .collect();
        Ok((transaction, appended))
    }
}

impl crate::runs::types::RunReadHost for AssetRunHost {
    fn copy_run_page(runs: &[Self::Record]) -> Option<Vec<Self::Record>> {
        Some(runs.to_vec())
    }

    type Event = AssetRunEvent;
    async fn run_events(
        transaction: ControlTransaction,
        scope: &crate::evidence::models::RunRecallScope,
        (after, limit, types): crate::runs::types::RunEventPage<'_>,
    ) -> Result<(ControlTransaction, Vec<AssetRunEvent>), ControlError> {
        asset_events(transaction, scope, (after, limit), types).await
    }
    type Output = AssetRunOutput;
    async fn run_output(
        transaction: ControlTransaction,
        scope: &crate::evidence::models::RunRecallScope,
    ) -> Result<(ControlTransaction, AssetRunOutput), ControlError> {
        let ended = ["run_finished".to_owned()];
        let (transaction, events) =
            asset_events(transaction, scope, (0, OUTPUT_EVENTS), &ended).await?;
        let errors: Vec<AssetRunEvent> = events
            .into_iter()
            .filter(|event| event.outcome.as_deref() != Some("success") && event.message.is_some())
            .collect();
        Ok((transaction, AssetRunOutput { errors }))
    }
    fn output_summary(output: &AssetRunOutput) -> serde_json::Value {
        serde_json::json!({"errors": output.errors.len()})
    }
    async fn node_paths(
        transaction: ControlTransaction,
        nodes: BTreeMap<Uuid, BTreeSet<String>>,
    ) -> Result<(ControlTransaction, crate::runs::types::NodePaths), ControlError> {
        let mut transaction = transaction;
        let mut paths: BTreeMap<(Uuid, String), String> = BTreeMap::new();
        for (snapshot_id, keys) in nodes {
            let definitions;
            (transaction, definitions) = node_definitions(transaction, snapshot_id, keys).await?;
            for (key, definition) in definitions {
                if let Some(path) = definition["path"].as_str() {
                    paths.insert((snapshot_id, key), path.replace('\\', "/"));
                }
            }
        }
        Ok((transaction, paths))
    }
    async fn shown_runs(
        mut transaction: ControlTransaction,
        _: Uuid,
        (location_id, target, _): (Uuid, &str, BTreeSet<String>),
        mut runs: Vec<AssetRunRecord>,
    ) -> Result<(ControlTransaction, Vec<AssetRunRecord>), ControlError> {
        if runs.iter().any(|run| run.name_generation.is_none()) {
            (transaction, runs) = with_generations(transaction, runs).await?;
        }
        let skipped: BTreeSet<_> = runs
            .iter()
            .flat_map(|run| &run.skipped_versions)
            .map(|skip| skip.generation)
            .collect();
        let mut versions: BTreeMap<i64, i64> = BTreeMap::new();
        for chunk in skipped
            .into_iter()
            .collect::<Vec<_>>()
            .chunks(crate::runs::constants::NODES_PER_STATEMENT)
        {
            let rows;
            (transaction, rows) = query(
                transaction,
                &format!(
                    "SELECT s.generation, p.generation AS version FROM {{prefix}}snapshots s \
                    JOIN {{prefix}}publications p ON p.snapshot_id=s.snapshot_id \
                    WHERE s.location_id=$1 AND s.target=$2 AND s.generation IN ({})",
                    Parameter::placeholders(3..=chunk.len() + 2)
                ),
                [Parameter::Id(location_id), Parameter::Text(target.into())]
                    .into_iter()
                    .chain(chunk.iter().copied().map(Parameter::Integer))
                    .collect(),
            )
            .await?;
            for row in rows {
                if let (Some(generation), Some(version)) =
                    (row["generation"].as_i64(), row["version"].as_i64())
                {
                    versions.insert(generation, version);
                }
            }
        }
        for run in &mut runs {
            run.skipped_versions.retain_mut(|skip| {
                let Some(version) = versions.get(&skip.generation) else {
                    return false;
                };
                skip.generation = *version;
                true
            });
        }
        Ok((transaction, runs))
    }

    async fn run_edges(
        transaction: ControlTransaction,
        run_id: Uuid,
    ) -> Result<(ControlTransaction, Vec<crate::runs::models::RunEdgeRecord>), ControlError> {
        let body = transaction.hex_column("d.body");
        let (transaction, rows) = dagnet_store::store::main::query::query(
            transaction,
            &format!(
                "SELECT DISTINCT rn.node_key, {body} AS body FROM {{prefix}}run_nodes rn JOIN {{prefix}}runs r ON r.run_id=rn.run_id \
                 JOIN {{prefix}}snapshot_nodes n ON n.snapshot_id=r.snapshot_id AND n.node_key=rn.node_key \
                 JOIN {{prefix}}node_definitions d ON d.node_hash=n.node_hash \
                 WHERE r.run_id=$1 OR r.parent_run_id=$1"
            ),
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

/// The events of the invocations in `scope` after storage cursor `after`, oldest first, at most `limit` (capped at 5,000), of `types` or of every type when empty.
async fn asset_events(
    transaction: ControlTransaction,
    scope: &crate::evidence::models::RunRecallScope,
    (after, limit): (i64, u32),
    types: &[String],
) -> Result<(ControlTransaction, Vec<AssetRunEvent>), ControlError> {
    use dagnet_store::store::models::Parameter;
    let namespaces = scope.namespaces();
    if namespaces.is_empty() {
        return Ok((transaction, Vec::new()));
    }
    let mut parameters: Vec<Parameter> = vec![
        Parameter::Integer(after),
        Parameter::Integer(i64::from(limit.min(5000))),
    ];
    let invocations = Parameter::placeholders(3..=namespaces.len() + 2);
    parameters.extend(namespaces.iter().cloned().map(Parameter::Text));
    let typed = if types.is_empty() {
        String::new()
    } else {
        let first = parameters.len() + 1;
        parameters.extend(types.iter().cloned().map(Parameter::Text));
        format!(
            " AND event_type IN ({})",
            Parameter::placeholders(first..=parameters.len())
        )
    };
    let (transaction, rows) = dagnet_store::store::main::query::query(
        transaction,
        &format!(
            "SELECT storage_id, event_id, invocation_id, occurred_at, event_type, producer, payload FROM {{events}} \
             WHERE storage_id>$1 AND invocation_id IN ({invocations}){typed} ORDER BY storage_id LIMIT $2"
        ),
        parameters,
    )
    .await?;
    let events: Vec<AssetRunEvent> = rows
        .into_iter()
        .map(asset_event)
        .collect::<Result<_, _>>()?;
    Ok((transaction, events))
}

/// One stored event as an asset run's history shows it.
fn asset_event(mut row: Row) -> Result<AssetRunEvent, ControlError> {
    let payload: serde_json::Value = match row.remove("payload") {
        Some(serde_json::Value::String(text)) => {
            serde_json::from_str(&text).map_err(|error| ControlError::Invalid(error.to_string()))?
        }
        Some(other) => other,
        None => serde_json::Value::Null,
    };
    if matches!(
        row["event_type"].as_str(),
        Some("node_resource_leased" | "node_resource_released" | "node_resource_expired")
    ) {
        for key in [
            "lease_id",
            "node_key",
            "attempt",
            "host_id",
            "unit_id",
            "amount_microunits",
            "memory_bytes",
            "reason",
        ] {
            row.insert(key.into(), payload[key].clone());
        }
        return dagnet_store::store::main::decode_row::decode_row(row);
    }
    let change = &payload["change"]["change"];
    if matches!(row["event_type"].as_str(), Some("node_result")) {
        for field in [
            "source_run_id",
            "version",
            "committed_at",
            "reuse_reason",
            "inputs",
        ] {
            row.insert(field.into(), change[field].clone());
        }
    }
    let text = |value: &serde_json::Value| value.as_str().map(str::to_owned);
    if change["reason"] == crate::scheduler::constants::MEMORY_LIMIT_EXCEEDED {
        for field in ["reason", "used_bytes", "leased_bytes"] {
            row.insert(field.into(), change[field].clone());
        }
    }
    row.insert("node_key".into(), change["node_key"].clone());
    row.insert(
        "outcome".into(),
        change.get("outcome").unwrap_or(&change["status"]).clone(),
    );
    row.insert(
        "message".into(),
        text(&change["reason"]).map_or(serde_json::Value::Null, serde_json::Value::String),
    );
    row.insert("step".into(), change["step"].clone());
    row.insert("duration_ms".into(), change["duration_ms"].clone());
    dagnet_store::store::main::decode_row::decode_row(row)
}

/// The published definitions of `keys` in one snapshot, by key.
async fn node_definitions(
    transaction: ControlTransaction,
    snapshot_id: Uuid,
    keys: BTreeSet<String>,
) -> Result<(ControlTransaction, BTreeMap<String, serde_json::Value>), ControlError> {
    use dagnet_store::store::models::Parameter;
    let body = transaction.hex_column("d.body");
    let mut parameters: Vec<Parameter> = vec![Parameter::Id(snapshot_id)];
    let placeholders = Parameter::placeholders(2..=keys.len() + 1);
    parameters.extend(keys.into_iter().map(Parameter::Text));
    let (transaction, rows) = dagnet_store::store::main::query::query(
        transaction,
        &format!(
            "SELECT n.node_key, {body} AS body FROM {{prefix}}snapshot_nodes n \
             JOIN {{prefix}}node_definitions d ON d.node_hash=n.node_hash \
             WHERE n.snapshot_id=$1 AND n.node_key IN ({placeholders})"
        ),
        parameters,
    )
    .await?;
    let mut definitions: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    for row in rows {
        let key = row["node_key"].as_str().unwrap_or_default().to_owned();
        let body: serde_json::Value = serde_json::from_slice(
            &dagnet_store::store::main::decompress::decompress(&row["body"])?,
        )
        .map_err(|error| ControlError::Schema(format!("stored node {key}: {error}")))?;
        definitions.insert(key, body["definition"].clone());
    }
    Ok((transaction, definitions))
}

impl RunPermission for Action {
    const RERUN: Self = Self::RunRerun;
    const CANCEL: Self = Self::RunCancel;
}
