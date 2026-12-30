//! Record the allocation and the run's event cursor in the same writer turn.
use crate::scheduler::_helpers::asset::events::append;
use crate::scheduler::models::{LeaseUpdate, SchedulerState};
use chrono::TimeDelta;
use dagnet_control::inventory::{
    main::admit::admit,
    models::{Admission, Lease, NodeAttempt},
};
use dagnet_control::scheduler::{main::check_lease::check_lease, models::SchedulerLease};
use dagnet_store::store::{
    errors::ControlError,
    main::{query::query, query_records::query_records},
    models::{ControlTransaction, LeaseStep, Parameter},
};
use serde_json::json;
use uuid::Uuid;

impl SchedulerState {
    pub fn with_placement_timeout(mut self, setting: Option<&str>) -> Result<Self, ControlError> {
        if let Some(text) = setting {
            self.placement_timeout = Some(dagnet_cursor::algebra::main::parse_duration::parse_duration(text.trim())
            .and_then(|duration| duration.fixed_seconds())
            .filter(|seconds| *seconds > 0)
            .and_then(TimeDelta::try_seconds)
            .ok_or_else(||ControlError::Invalid(format!("placement_timeout must be a positive fixed duration such as \"10m\", not {text:?}")))?);
        }
        Ok(self)
    }

    pub async fn admit_node(
        &self,
        (tx, leader): (ControlTransaction, &SchedulerLease),
        node: &NodeAttempt<'_>,
    ) -> Result<(ControlTransaction, Admission), ControlError> {
        let tx = check_lease(
            tx,
            leader,
            LeaseStep {
                name: "placing a node",
                run_id: Some(node.run_id),
            },
        )
        .await?;
        let (tx, existing_wait) = query(
            tx,
            "SELECT 1 AS waiting FROM {prefix}node_resource_waits WHERE run_id=$1 AND node_key=$2",
            vec![
                Parameter::Id(node.run_id),
                Parameter::Text(node.node_key.into()),
            ],
        )
        .await?;
        let (mut tx, decision) = admit(tx, node, self.placement_timeout).await?;
        let tx = match &decision {
            Admission::Granted(host, leases) => {
                record(
                    tx,
                    (node.run_id, *host),
                    leases,
                    ("node_resource_leased", "capacity_available"),
                )
                .await?
            }
            Admission::Waiting(_) => {
                if existing_wait.is_empty() {
                    tx.changes
                        .insert(crate::changes::models::Change::Run(node.run_id));
                }
                tx
            }
            Admission::TimedOut => failed(tx, node, "placement_timeout").await?,
            Admission::Unplaceable => {
                failed(
                    tx,
                    node,
                    "unplaceable: no live worker eligible for this run can fit the request",
                )
                .await?
            }
        };
        Ok((tx, decision))
    }
}

/// End only this node. Other nodes may still hold resources in the same run.
async fn failed(
    tx: ControlTransaction,
    node: &NodeAttempt<'_>,
    reason: &str,
) -> Result<ControlTransaction, ControlError> {
    let id = Uuid::new_v5(&node.claim_id, node.node_key.as_bytes());
    let run = node.run_id;
    let now = tx.now;
    let payload = json!({"change":{"run_id":run,"event_id":id,"claim_id":node.claim_id,
        "change":{"kind":"node_finished","node_key":node.node_key,"status":"failed","reason":reason}}});
    let (tx, ids) = append(tx, vec![((run, id), "node_finished", payload)]).await?;
    let (tx, _) = query(tx, "UPDATE {prefix}run_nodes SET status='failed',ended_at=$3,finished_storage_id=$4,changed_storage_id=$4,error_code=$5 WHERE run_id=$1 AND node_key=$2",
        vec![Parameter::Id(run),Parameter::Text(node.node_key.into()),Parameter::Time(now),Parameter::Integer(ids[0]),Parameter::Text(reason.split(':').next().unwrap_or(reason).into())]).await?;
    advance(tx, run, ids[0]).await
}

async fn record(
    tx: ControlTransaction,
    (run, host): (Uuid, Uuid),
    leases: &[Lease],
    (kind, reason): (&str, &str),
) -> Result<ControlTransaction, ControlError> {
    let events: Vec<_> = leases.iter().map(|lease| {
        let payload = json!({"lease_id":lease.lease_id,"node_key":lease.node_key,
            "attempt":lease.attempt,"host_id":host,"unit_id":lease.unit_id,
            "amount_microunits":lease.amount_microunits,"memory_bytes":lease.memory_bytes,"reason":reason});
        ((run, Uuid::now_v7()), kind, payload)
    }).collect();
    let (tx, cursors) = append(tx, events).await?;
    let Some(&cursor) = cursors.last() else {
        return Ok(tx);
    };
    advance(tx, run, cursor).await
}

async fn advance(
    tx: ControlTransaction,
    run: Uuid,
    cursor: i64,
) -> Result<ControlTransaction, ControlError> {
    Ok(query(
        tx,
        "UPDATE {prefix}runs SET last_event_storage_id=$1 WHERE run_id=$2",
        vec![Parameter::Integer(cursor), Parameter::Id(run)],
    )
    .await?
    .0)
}
impl LeaseUpdate {
    /// Require an original lease ID so delayed updates cannot change a replacement allocation.
    pub async fn apply(
        self,
        (tx, leader): (ControlTransaction, &SchedulerLease),
        node: &NodeAttempt<'_>,
        lease_id: Uuid,
    ) -> Result<ControlTransaction, ControlError> {
        let tx = check_lease(
            tx,
            leader,
            LeaseStep {
                name: "updating a node lease",
                run_id: Some(node.run_id),
            },
        )
        .await?;
        let now = tx.now;
        let key = vec![
            Parameter::Id(node.run_id),
            Parameter::Text(node.node_key.into()),
            Parameter::Integer(node.attempt),
            Parameter::Id(node.session_id),
        ];
        let mut params = key.clone();
        params.extend([
            Parameter::Id(lease_id),
            Parameter::Id(node.claim_id),
            Parameter::Time(now),
        ]);
        let (tx, rows) = query(tx,
        "SELECT s.host_id,r.cancel_requested_at, CASE \
         WHEN s.expires_at<=$7 OR l.expires_at<=$7 THEN 'expired' \
         WHEN r.worker_instance=$6 AND r.status IN ('launched','running') THEN 'active' \
         ELSE 'stale' END AS state \
         FROM {prefix}node_resource_leases l JOIN {prefix}runs r USING(run_id) \
         JOIN {prefix}sandbox_worker_sessions s USING(session_id) \
         WHERE l.run_id=$1 AND l.node_key=$2 AND l.attempt=$3 AND l.session_id=$4 AND l.lease_id=$5",params).await?;
        let stale = || ControlError::Invalid("node lease is no longer active".into());
        let row = rows.first().ok_or_else(stale)?;
        let active = matches!(row["state"].as_str(), Some("active"));
        let cancelling = !row["cancel_requested_at"].is_null();
        let (kind, reason) = match self {
            LeaseUpdate::Renew if active && !cancelling => {
                return Ok(query(
                    tx,
                    "UPDATE {prefix}node_resource_leases SET expires_at=\
                (SELECT expires_at FROM {prefix}sandbox_worker_sessions WHERE session_id=$4) \
                WHERE run_id=$1 AND node_key=$2 AND attempt=$3 AND session_id=$4",
                    key,
                )
                .await?
                .0);
            }
            LeaseUpdate::Finished(outcome)
                if active
                    && (!cancelling || outcome == crate::runs::models::RunOutcome::Cancelled) =>
            {
                ("node_resource_released", outcome.as_str())
            }
            LeaseUpdate::Fenced if matches!(row["state"].as_str(), Some("expired")) => {
                ("node_resource_expired", "fenced")
            }
            _ => return Err(stale()),
        };
        let host = serde_json::from_value(row["host_id"].clone()).map_err(|_| stale())?;
        let (tx, leases) = query_records::<Lease>(tx,
        "DELETE FROM {prefix}node_resource_leases WHERE run_id=$1 AND node_key=$2 AND attempt=$3 AND session_id=$4 \
         RETURNING lease_id,node_key,attempt,unit_id,amount_microunits,memory_bytes,expires_at",key).await?;
        record(tx, (node.run_id, host), &leases, (kind, reason)).await
    }
}
