//! Bind pinned asset jobs to the shared queue and lease fence.
use crate::changes::models::Change;
use crate::declarations::models::{JobDefinition, TriggerDefinition};
use crate::runs::{
    main::{
        liveness::monitor_runs::monitor_runs,
        queue::{insert_pending_nodes::insert_pending_nodes, queue_members::queue_members},
    },
    models::{Admission, QueuedRun, RunKind},
    types::{AdmissionRequest, RunHost},
};
use crate::scheduler::{
    _helpers::asset::events::{append, unresponsive},
    _helpers::asset::manual::{asset_nodes, selected_resources},
    models::{AssetRun, AssetRunHost, AssetScheduler},
    types::{PublishedSchedule, SchedulerHost},
};
use dagnet_control::scheduler::{
    main::check_lease::check_lease,
    models::{Schedule, SchedulerLease},
};
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, decode_row::decode_row, query::query},
    models::{
        ChangeKey, ControlStore, ControlTransaction, LeaseStep, Parameter, TransactionMode,
        UnreadableWording,
    },
    types::Row,
};
use serde_json::{Value, json};
use uuid::Uuid;

impl AdmissionRequest for AssetRun {
    fn ready_at(&self, now: chrono::DateTime<chrono::Utc>) -> bool {
        self.retry.is_none_or(|retry| retry.not_before <= now)
    }
    fn admission(&self) -> Admission<'_> {
        Admission {
            priority: self.priority,
            snapshot_id: self.snapshot_id,
            group: self.kind == RunKind::JobGroup,
            run_id: self.run_id,
            location_id: self.location_id,
            target: &self.target,
            parent_run_id: self.parent_run_id,
            exclusive_job: self
                .rerun_of_run_id
                .is_none()
                .then_some(self.job_key.as_str()),
            job_concurrency_limits: &self.job_concurrency_limits,
            write_set: &self.write_set,
        }
    }
}
impl AssetRun {
    /// Queue the run, and a group run's members with it.
    pub(crate) async fn enqueue(
        &self,
        tx: ControlTransaction,
    ) -> Result<ControlTransaction, ControlError> {
        let (tx, refusal) = self.try_enqueue(tx).await?;
        if let Some(reason) = refusal {
            return Err(ControlError::ResourcesUnsupported(reason));
        }
        Ok(tx)
    }

    pub(super) async fn try_enqueue(
        &self,
        tx: ControlTransaction,
    ) -> Result<(ControlTransaction, Option<String>), ControlError> {
        let (tx, nodes) = asset_nodes(tx, self.snapshot_id).await?;
        let requests = selected_resources(nodes, &self.selection);
        if self.rerun_of_run_id.is_some() {
            let pinned = super::resources::subset(&self.resolved_resources, &self.selection);
            let strict = !self.resource_overrides.is_empty()
                || self
                    .settings
                    .get("resources")
                    .and_then(Value::as_array)
                    .is_some_and(|values| !values.is_empty())
                || (!pinned.is_empty() && pinned != requests);
            let (tx, missing) = super::manual::unsupported(
                tx,
                (self.location_id, &self.target),
                (self.snapshot_id, self.kind, &self.job_key),
                (
                    if self.resolved_resources.is_empty() {
                        requests
                    } else {
                        pinned
                    },
                    strict,
                ),
            )
            .await?;
            if missing.is_some() {
                return Ok((tx, missing));
            }
            return Ok((self.enqueue_checked(tx).await?, None));
        }
        let (tx, resolved) = super::resources::fit(
            tx,
            self,
            (self.snapshot_id, &self.settings),
            (&self.selection, requests),
        )
        .await?;
        let resolved_resources = match resolved {
            Ok(resources) => resources,
            Err(reason) => return Ok((tx, Some(reason))),
        };
        let run = Self {
            resolved_resources,
            ..self.clone()
        };
        Ok((run.enqueue_checked(tx).await?, None))
    }

    /// Manual requests already checked the same pinned selection before looking for a waiting twin.
    pub(super) async fn enqueue_checked(
        &self,
        tx: ControlTransaction,
    ) -> Result<ControlTransaction, ControlError> {
        let (tx, members) = self.members(tx).await?;
        let runs: Vec<&AssetRun> = std::iter::once(self).chain(&members).collect();
        let tx = queue_members(tx, &runs, AssetRun::project, append).await?;
        Self::pending(tx, &runs).await
    }

    pub(crate) async fn refreeze(
        &self,
        tx: ControlTransaction,
    ) -> Result<(ControlTransaction, bool), ControlError> {
        let (tx, unclaimed) =
            crate::runs::main::queue::refreeze_queued_run::refreeze_queued_run(tx, self.project())
                .await?;
        if !unclaimed {
            return Ok((tx, false));
        }
        Ok((Self::pending(tx, &[self]).await?, true))
    }

    async fn pending(
        tx: ControlTransaction,
        runs: &[&AssetRun],
    ) -> Result<ControlTransaction, ControlError> {
        let mut nodes: Vec<Value> = Vec::new();
        for run in runs {
            for key in &run.selection {
                nodes.push(
                    json!({"run_id":run.run_id,"node_key":key,"writes":run.write_set.contains(key)}),
                );
            }
        }
        insert_pending_nodes(tx, nodes).await
    }

    /// A group run's member runs, one per member job that builds part of its selection; none for a job run.
    async fn members(
        &self,
        tx: ControlTransaction,
    ) -> Result<(ControlTransaction, Vec<AssetRun>), ControlError> {
        if self.kind != RunKind::JobGroup {
            return Ok((tx, Vec::new()));
        }
        let (tx, definitions) =
            <AssetRunHost as RunHost>::definitions(tx, self.snapshot_id).await?;
        let group = definitions.job_groups.get(&self.job_key).ok_or_else(|| {
            ControlError::Invalid("group is absent from the pinned snapshot".into())
        })?;
        let mut members: Vec<AssetRun> = Vec::new();
        for name in group.jobs.keys() {
            let job = definitions.jobs.get(name).ok_or_else(|| {
                ControlError::Invalid(format!(
                    "group member {name} is absent from the pinned snapshot"
                ))
            })?;
            let selection: std::collections::BTreeSet<String> = job
                .selection
                .intersection(&self.selection)
                .cloned()
                .collect();
            if selection.is_empty() {
                continue;
            }
            let member = |id: Uuid| Uuid::new_v5(&id, name.as_bytes());
            members.push(AssetRun {
                run_id: member(self.run_id),
                job_key: name.clone(),
                kind: RunKind::Job,
                parent_run_id: Some(self.run_id),
                member_attempt: None,
                retry: None,
                write_set: selection
                    .iter()
                    .filter(|key| key.starts_with("asset:"))
                    .cloned()
                    .collect(),
                resolved_resources: super::resources::subset(&self.resolved_resources, &selection),
                selection,
                settings: if self.no_job_settings {
                    Default::default()
                } else {
                    job.settings.clone()
                },
                job_concurrency_limits: job.job_concurrency_limits.clone(),
                select: Vec::new(),
                exclude: Vec::new(),
                rerun_of_run_id: self.rerun_of_run_id.map(member),
                chain_run_id: self.chain_run_id.map(member),
                ..self.clone()
            });
        }
        Ok((tx, members))
    }

    pub(super) fn project(&self) -> QueuedRun<'_> {
        QueuedRun {
            admission: self.admission(),
            image_id: None,
            kind: self.kind.as_str(),
            origin: crate::runs::types::RunRequestFields::origin(self).as_str(),
            job_key: Some(&self.job_key),
            root_run_id: self.parent_run_id.unwrap_or(self.run_id),
            trigger_id: self.trigger_id,
            tick_id: self.tick_id,
            rerun_of_run_id: self.rerun_of_run_id,
            requested_by: crate::runs::types::RunRequestFields::requested_by(self),
            selection: &self.selection,
            pending: self.selection.len(),
            stored: json!(self),
        }
    }
}
impl SchedulerHost for AssetScheduler {
    const MONITOR_BATCH_SIZE: usize = crate::runs::constants::MONITOR_BATCH_SIZE;
    type Definition = TriggerDefinition;
    type Job = JobDefinition<Value>;
    type Kind = String;
    type Inputs = std::collections::BTreeSet<String>;
    fn log(line: &str) {
        use std::io::Write;
        let _ = writeln!(std::io::stderr().lock(), "{line}");
    }
    fn trigger_change(id: Uuid) -> ChangeKey {
        Change::Trigger(id).into()
    }
    async fn monitor(store: &ControlStore, lease: &SchedulerLease) -> Result<usize, ControlError> {
        crate::scheduler::models::AssetClaim::expire_remote(store, lease).await?;
        monitor_runs(store, lease, unresponsive).await
    }
    fn decode(row: Row) -> Result<PublishedSchedule<Self>, ControlError> {
        let snapshot_id = serde_json::from_value(row["snapshot_id"].clone())
            .map_err(|e| ControlError::Invalid(e.to_string()))?;
        decode_row(row).map_err(|error| ControlError::UnreadableSnapshot {
            snapshot_id,
            run_id: None,
            detail: error.to_string(),
            wording: UnreadableWording {
                run: "Cannot read the run's snapshot",
                request: "Cannot read the published schedule",
            },
        })
    }
    fn schedule(trigger: &PublishedSchedule<Self>) -> &Schedule {
        &trigger.definition_json.schedule
    }
    fn queues(trigger: &PublishedSchedule<Self>) -> bool {
        trigger.job_json.overlap.is_queue()
    }
    fn covers(request: &Value) -> bool {
        request["narrowing"].is_null() && request["selection"].is_array()
    }
    async fn freeze(
        tx: ControlTransaction,
        trigger: &PublishedSchedule<Self>,
    ) -> Result<(ControlTransaction, Self::Inputs), ControlError> {
        if trigger.run_kind == RunKind::JobGroup.as_str() {
            return Ok((tx, std::collections::BTreeSet::new()));
        }
        Ok((
            tx,
            trigger
                .job_json
                .selection
                .iter()
                .filter(|n| n.starts_with("asset:"))
                .cloned()
                .collect(),
        ))
    }
    async fn queue(
        tx: ControlTransaction,
        (trigger, writes): (&PublishedSchedule<Self>, &Self::Inputs),
        (run_id, tick_id): (Uuid, Uuid),
    ) -> Result<ControlTransaction, ControlError> {
        let job = &trigger.job_json;
        let request = AssetRun {
            run_id,
            tick_id: Some(tick_id),
            resource_overrides: Vec::new(),
            no_job_settings: false,
            reuse: false,
            resolved_resources: Default::default(),
            trigger_id: Some(trigger.trigger_id),
            requested_by: None,
            priority: 0,
            snapshot: None,
            select: Vec::new(),
            exclude: Vec::new(),
            location_id: trigger.location_id,
            target: trigger.target.clone(),
            snapshot_id: trigger.snapshot_id,
            job_key: trigger.job_key.clone(),
            selection: job.selection.clone(),
            write_set: writes.clone(),
            settings: job.settings.clone(),
            job_concurrency_limits: job.job_concurrency_limits.clone(),
            rerun_of_run_id: None,
            chain_run_id: None,
            kind: if trigger.run_kind == RunKind::JobGroup.as_str() {
                RunKind::JobGroup
            } else {
                RunKind::Job
            },
            parent_run_id: None,
            member_attempt: None,
            retry: None,
        };
        request.enqueue(tx).await
    }
    async fn sensor(
        store: &ControlStore,
        lease: &SchedulerLease,
        scope: (Uuid, Option<&str>),
    ) -> Result<Option<usize>, ControlError> {
        use crate::sensors::{
            main::{
                begin_sensor_evaluation::begin_sensor_evaluation, complete_sensor::complete_sensor,
            },
            models::AssetSensor,
        };
        let Some(request) = begin_sensor_evaluation::<AssetSensor>(store, lease, scope).await?
        else {
            return Ok(None);
        };
        complete_sensor(store, lease, &request).await?;
        Ok(Some(0))
    }
    async fn skip(
        store: &ControlStore,
        lease: &SchedulerLease,
        id: Uuid,
        error: Option<&ControlError>,
    ) -> Result<(), ControlError> {
        let tx = check_lease(
            begin(store, TransactionMode::Write).await?,
            lease,
            LeaseStep {
                name: "skipping a trigger",
                run_id: None,
            },
        )
        .await?;
        let retry = tx.now + chrono::TimeDelta::seconds(60);
        let (mut tx, _) = query(
            tx,
            "UPDATE {prefix}trigger_state SET next_due_at=$2 WHERE trigger_id=$1",
            vec![Parameter::Id(id), Parameter::Time(retry)],
        )
        .await?;
        tx.changes.insert(Change::Trigger(id));
        commit(tx).await?;
        Self::log(&format!(
            "Skipped trigger {id}: {}",
            error.map_or_else(|| "unreadable snapshot".into(), ToString::to_string)
        ));
        Ok(())
    }
}

/// Runs stored before groups ran are job runs.
pub(crate) const fn job_kind() -> RunKind {
    RunKind::Job
}
