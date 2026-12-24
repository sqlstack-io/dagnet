//! The child writes only terminal statuses to a private file. Treat its contents as untrusted.
use crate::runs::models::RunOutcome;
use crate::scheduler::_helpers::asset::events::append;
use crate::scheduler::models::{AssetClaim, AssetWorker};
use dagnet_store::store::{
    errors::ControlError,
    main::query::query,
    models::{ControlTransaction, Parameter},
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    io::{Read, Seek},
};
use uuid::Uuid;

impl AssetWorker {
    pub(super) fn outcomes(&mut self) -> Result<BTreeMap<String, RunOutcome>, &'static str> {
        let report = self.report.as_mut().ok_or("Missing worker report")?;
        report.rewind().map_err(|_| "Unreadable worker report")?;
        let selection = &self.claim.request.selection;
        let limit = selection
            .iter()
            .map(|key| 6 * key.len() + 20)
            .sum::<usize>()
            + 2;
        let nodes: BTreeMap<String, RunOutcome> =
            serde_json::from_reader(report.take(limit as u64))
                .map_err(|_| "Invalid worker report")?;
        (nodes.keys().eq(selection.iter())
            && nodes.values().all(|value| {
                matches!(
                    value,
                    RunOutcome::Success
                        | RunOutcome::Warn
                        | RunOutcome::Failed
                        | RunOutcome::Skipped
                )
            }))
        .then_some(nodes)
        .ok_or("Worker results do not match the selection")
    }
}
impl AssetClaim {
    pub(super) async fn project_outcomes(
        &self,
        mut tx: ControlTransaction,
        nodes: &BTreeMap<String, RunOutcome>,
    ) -> Result<ControlTransaction, ControlError> {
        let run = self.request.run_id;
        let now = tx.now;
        for (key, status) in nodes {
            let id = Uuid::new_v5(&self.claim_id, key.as_bytes());
            let check = key.starts_with("check:");
            let kind = if check {
                "check_finished"
            } else {
                "node_finished"
            };
            let change = json!({"change":{"run_id":run,"event_id":id,"claim_id":self.claim_id,"change":{"kind":kind,"node_key":key,"status":status}}});
            let ids;
            (tx, ids) = append(tx, vec![((run, id), kind, change)]).await?;
            if check && self.request.selection.contains(key) {
                (tx, _) = query(
                    tx,
                    "INSERT INTO {prefix}run_nodes (run_id, node_key, status, writes) VALUES ($1, $2, 'pending', FALSE) ON CONFLICT DO NOTHING",
                    vec![Parameter::Id(run), Parameter::Text(key.clone())],
                )
                .await?;
            }
            (tx,_)=query(tx,"UPDATE {prefix}run_nodes SET status=$3,kind=$4,ended_at=$5,finished_storage_id=$6,changed_storage_id=$6 WHERE run_id=$1 AND node_key=$2 AND status='pending'",vec![Parameter::Id(run),Parameter::Text(key.clone()),Parameter::Text(status.as_str().into()),Parameter::Text(if check {"check"}else{"node"}.into()),Parameter::Time(now),Parameter::Integer(ids[0])]).await?;
        }
        Ok(tx)
    }
}
