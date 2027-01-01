//! The child writes each node's start and finish, then the terminal statuses, to a private file. Treat its contents as untrusted.
use crate::runs::models::RunOutcome;
use crate::scheduler::_helpers::asset::events::append;
use crate::scheduler::models::{AssetClaim, AssetRunProcess};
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

impl AssetRunProcess {
    /// The report's terminal statuses, read after at most a start and a finish line per node and each step's lines; a report from a run process that predates the lines is the outcomes alone.
    pub(super) fn outcomes(&mut self) -> Result<BTreeMap<String, RunOutcome>, &'static str> {
        if let Some(broken) = self.told.broken {
            return Err(broken);
        }
        if !self.told.partial.is_empty() {
            return Err("Incomplete result evidence");
        }
        if !self.held.is_empty() || !self.waiting.is_empty() {
            return Err("Run process exited before reporting a leased node's outcome");
        }
        let report = self.report.as_mut().ok_or("Missing run process report")?;
        report
            .seek(std::io::SeekFrom::Start(self.told.read))
            .map_err(|_| "Unreadable run process report")?;
        let selection = &self.claim.request.selection;
        let limit = selection
            .iter()
            .map(|key| 6 * key.len() + 20)
            .sum::<usize>()
            + 2;
        let lines = (4 * selection.len() + 2 * super::live_report::STEPS.len())
            * (super::live_report::longest_line(selection) + 1);
        let mut bytes: Vec<u8> = Vec::new();
        report
            .take((lines + limit + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| "Unreadable run process report")?;
        let last = bytes
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |at| at + 1);
        let mut seen = self.told.seen.clone();
        for line in bytes[..last].split_inclusive(|b| *b == b'\n') {
            seen.record(&super::live_report::told_line(
                &line[..line.len() - 1],
                selection,
                &seen,
            )?);
        }
        if seen.evidence != self.told.seen.evidence || bytes.len() - last > limit {
            return Err("Invalid run process report");
        }
        let nodes: BTreeMap<String, RunOutcome> =
            serde_json::from_slice(&bytes[last..]).map_err(|_| "Invalid run process report")?;
        if seen.requested != self.told.seen.requested
            || seen.released != self.told.seen.released
            || seen.requested.iter().any(|key| {
                !seen.finished.contains_key(key)
                    || seen.finished.get(key) != self.told.seen.finished.get(key)
            })
        {
            return Err("Run process results do not match its lease requests");
        }
        if seen
            .finished
            .iter()
            .any(|(key, status)| nodes.get(key) != Some(status))
        {
            return Err("Run process results do not match what it reported");
        }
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
        .ok_or("Run process results do not match the selection")
    }
}
impl AssetClaim {
    pub(super) async fn project_outcomes(
        &self,
        mut tx: ControlTransaction,
        nodes: &BTreeMap<String, RunOutcome>,
        memory: Option<(i64, i64)>,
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
            let mut change = json!({"change":{"run_id":run,"event_id":id,"claim_id":self.claim_id,"change":{"kind":kind,"node_key":key,"status":status}}});
            if let Some((used, leased)) = memory {
                let detail = &mut change["change"]["change"];
                detail["reason"] = json!(crate::scheduler::constants::MEMORY_LIMIT_EXCEEDED);
                detail["used_bytes"] = json!(used);
                detail["leased_bytes"] = json!(leased);
                (tx, _) = query(tx,"UPDATE {prefix}run_nodes SET error_code='memory_limit_exceeded' WHERE run_id=$1 AND node_key=$2",vec![Parameter::Id(run), Parameter::Text(key.clone())]).await?;
            } else if !check && *status == RunOutcome::Failed {
                let prior;
                (tx, prior) = query(
                    tx,
                    "SELECT payload FROM {events} WHERE event_id=$1",
                    vec![Parameter::Text(id.to_string())],
                )
                .await?;
                if let Some(row) = prior.first() {
                    let previous = &row["payload"]["change"]["change"];
                    for field in ["reason", "used_bytes", "leased_bytes"] {
                        if let Some(value) = previous.get(field) {
                            change["change"]["change"][field] = value.clone();
                        }
                    }
                }
            }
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
            (tx,_)=query(tx,"UPDATE {prefix}run_nodes SET status=$3,kind=$4,ended_at=$5,finished_storage_id=$6,changed_storage_id=$6 WHERE run_id=$1 AND node_key=$2 AND status IN ('pending','running')",vec![Parameter::Id(run),Parameter::Text(key.clone()),Parameter::Text(status.as_str().into()),Parameter::Text(if check {"check"}else{"node"}.into()),Parameter::Time(now),Parameter::Integer(ids[0])]).await?;
        }
        Ok(tx)
    }
}
