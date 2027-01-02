//! Only the lease holder projects a local process's observed start and exit.
use crate::runs::{
    main::{
        changes::{apply_event::apply_event, project_state::project_state},
        claims::release_nodes::release_nodes,
    },
    models::{Projection, RunAuthority, RunEvent, RunOutcome, Transition},
};
use crate::scheduler::_helpers::asset::events::append;
use crate::scheduler::models::{AssetChangeRequest, AssetClaim};
use dagnet_control::scheduler::models::SchedulerLease;
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, query::query},
    models::{ControlStore, ControlTransaction, Parameter, TransactionMode},
};
use serde_json::json;
use uuid::Uuid;

impl AssetClaim {
    /// A poll can lose ownership between authentication and projection.
    pub(super) async fn live_claim(
        &self,
        tx: ControlTransaction,
    ) -> Result<ControlTransaction, ControlError> {
        let now = tx.now;
        let (tx, rows) = query(tx,
            "SELECT run_id FROM {prefix}runs r WHERE run_id=$1 AND worker_instance=$2 \
             AND (sandbox_worker_session_id IS NULL OR EXISTS (SELECT 1 FROM {prefix}sandbox_worker_sessions s \
             WHERE s.session_id=r.sandbox_worker_session_id AND s.expires_at>$3))",
            vec![Parameter::Id(self.request.run_id),Parameter::Id(self.claim_id),Parameter::Time(now)]).await?;
        if rows.is_empty() {
            return Err(ControlError::Invalid("Run process lost its claim".into()));
        }
        Ok(tx)
    }

    /// Record this claimed run starting (`outcome` `None`) or ending with `outcome`, each node in `nodes` ending as reported, as the lease holder that watches its run process does; a check the run process started and never finished ends with the run.
    pub async fn progress(
        &self,
        (store, lease): (&ControlStore, &SchedulerLease),
        outcome: Option<RunOutcome>,
        reason: &str,
        nodes: &std::collections::BTreeMap<String, RunOutcome>,
    ) -> Result<(), ControlError> {
        let tx = begin(store, TransactionMode::Write).await?;
        let tx = self.live_claim(tx).await?;
        commit(
            self.progress_in((tx, lease), outcome, reason, nodes)
                .await?,
        )
        .await
    }

    pub(crate) async fn progress_in(
        &self,
        (tx, lease): (ControlTransaction, &SchedulerLease),
        outcome: Option<RunOutcome>,
        reason: &str,
        nodes: &std::collections::BTreeMap<String, RunOutcome>,
    ) -> Result<ControlTransaction, ControlError> {
        let run = self.request.run_id;
        let kind = if outcome.is_some() {
            "run_finished"
        } else {
            "run_started"
        };
        let id = Uuid::new_v5(&self.claim_id, kind.as_bytes());
        let request = RunEvent {
            run_id: run,
            event_id: id,
            claim_id: Some(self.claim_id),
            transition: if outcome.is_some() {
                Transition::Finish {
                    requires_run_process: true,
                }
            } else {
                Transition::Starting
            },
        };
        let change = json!({"run_id":run,"event_id":id,"claim_id":self.claim_id,"change":{"kind":kind,"outcome":outcome,"reason":reason}});
        let (tx, _) = apply_event(
            tx,
            (RunAuthority::Scheduler(lease), None),
            (&request, &change),
            (
                async |tx| Ok(tx),
                async |tx, _, _| {
                    let tx = self.project_outcomes(tx, nodes, None).await?;
                    let (mut tx, ids) =
                        append(tx, vec![((run, id), kind, json!({"change":change}))]).await?;
                    let cursor = ids[0];
                    if let Some(result) = outcome {
                        let now = tx.now;
                        (tx, _) = query(tx,"INSERT INTO {prefix}node_attempts \
                            (run_id,node_key,attempt,claim_id,worker_session_id,event_kind,recorded_at,expires_at,outcome) \
                            SELECT a.run_id,a.node_key,a.attempt,a.claim_id,a.worker_session_id,'finish',$2,a.expires_at,$3 \
                            FROM {prefix}node_attempts a WHERE a.run_id=$1 AND a.event_kind='claim' \
                            AND NOT EXISTS (SELECT 1 FROM {prefix}node_attempts f WHERE f.claim_id=a.claim_id AND f.event_kind='finish')",
                            vec![Parameter::Id(run),Parameter::Time(now),Parameter::Text(if result==RunOutcome::Cancelled {"cancelled"}else{"failed"}.into())]).await?;
                        (tx, _) = query(
                            tx,
                            "UPDATE {prefix}run_nodes SET status=$2, ended_at=$3, changed_storage_id=$4 WHERE run_id=$1 AND kind='check' AND status='running'",
                            vec![
                                Parameter::Id(run),
                                Parameter::Text(if result == RunOutcome::Cancelled { "cancelled" } else { "failed" }.into()),
                                Parameter::Time(now),
                                Parameter::Integer(cursor),
                            ],
                        )
                        .await?;
                    }

                    let projection = match outcome {
                        None => Projection::Started,
                        Some(result) => Projection::Finished {
                            outcome: result,
                            reason,
                            check_blocked: false,
                        },
                    };
                    tx = project_state::<AssetChangeRequest>(
                        tx,
                        (run, id, cursor),
                        projection,
                        async |tx, _| Ok((tx, false)),
                    )
                    .await?;
                    if outcome.is_some() {
                        release_nodes(tx, append, run, None).await
                    } else {
                        Ok(query(
                            tx,
                            "UPDATE {prefix}runs SET last_event_storage_id=$2 WHERE run_id=$1",
                            vec![Parameter::Id(run), Parameter::Integer(cursor)],
                        )
                        .await?
                        .0)
                    }
                },
            ),
        )
        .await?;
        Ok(tx)
    }
}
