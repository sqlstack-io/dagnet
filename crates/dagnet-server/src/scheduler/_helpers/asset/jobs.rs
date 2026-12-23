//! Bind pinned asset jobs to the shared queue and lease fence.
use crate::changes::models::Change;
use crate::declarations::models::{JobDefinition, TriggerDefinition};
use crate::runs::{
    main::{
        liveness::monitor_runs::monitor_runs,
        queue::{insert_pending_nodes::insert_pending_nodes, queue_members::queue_members},
    },
    models::{Admission, QueuedRun},
    types::AdmissionRequest,
};
use crate::scheduler::{
    _helpers::asset::events::{append, unresponsive},
    models::{AssetRun, AssetScheduler},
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
    fn ready_at(&self, _: chrono::DateTime<chrono::Utc>) -> bool {
        true
    }
    fn admission(&self) -> Admission<'_> {
        Admission {
            priority: self.priority,
            snapshot_id: self.snapshot_id,
            group: false,
            run_id: self.run_id,
            location_id: self.location_id,
            target: &self.target,
            parent_run_id: None,
            exclusive_job: Some(&self.job_key),
            pools: &self.pools,
            write_set: &self.write_set,
        }
    }
}
impl AssetRun {
    pub(crate) async fn enqueue(
        &self,
        tx: ControlTransaction,
    ) -> Result<ControlTransaction, ControlError> {
        let tx = queue_members(tx, &[self], AssetRun::project, append).await?;
        let nodes: Vec<Value> = self
            .selection
            .iter()
            .map(|key| json!({"run_id":self.run_id,"node_key":key,"writes":self.write_set.contains(key)}))
            .collect();
        insert_pending_nodes(tx, nodes).await
    }

    pub(super) fn project(&self) -> QueuedRun<'_> {
        QueuedRun {
            admission: self.admission(),
            image_id: None,
            kind: "job",
            origin: crate::runs::types::RunRequestFields::origin(self).as_str(),
            job_key: Some(&self.job_key),
            root_run_id: self.run_id,
            trigger_id: self.trigger_id,
            tick_id: self.tick_id,
            rerun_of_run_id: None,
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
            pools: job.pools.clone(),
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
