//! Append the scheduler's durable facts in the same writer turn as each projection.
use crate::changes::models::Change;
use crate::runs::main::changes::project_state::project_state;
use crate::runs::models::Projection;
use crate::scheduler::models::{AssetChange, AssetChangeRequest};
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_store::store::{
    errors::ControlError,
    main::query::query,
    models::{ControlTransaction, Parameter},
    types::Row,
};
use serde_json::{Value, json};
use uuid::Uuid;
impl crate::runs::types::StopEvent for AssetChangeRequest {
    fn cancellation(self) -> Option<(Uuid, (String, String, bool))> {
        match self.change {
            AssetChange::CancelRequested { actor, reason } => {
                Some((self.run_id, (actor, reason, false)))
            }
            AssetChange::ForceCancelRequested { actor, reason } => {
                Some((self.run_id, (actor, reason, true)))
            }
            _ => None,
        }
    }
    fn stopping(self) -> Option<(String, u32)> {
        match self.change {
            AssetChange::NodeStopping {
                node_key,
                grace_seconds,
            } => Some((node_key, grace_seconds)),
            _ => None,
        }
    }
}

/// One event to store: its run and event ID, its type and its payload.
pub(crate) type AssetEvent<'a> = ((Uuid, Uuid), &'a str, Value);

pub(crate) async fn append(
    mut tx: ControlTransaction,
    events: Vec<AssetEvent<'_>>,
) -> Result<(ControlTransaction, Vec<i64>), ControlError> {
    let mut cursors: Vec<i64> = Vec::with_capacity(events.len());
    for ((run, id), kind, payload) in events {
        let now = tx.now;
        let digest = sha256_hex(
            &serde_json::to_vec(&(run, kind, &payload))
                .map_err(|e| ControlError::Invalid(e.to_string()))?,
        );
        let rows;
        (tx,rows)=query(tx,"INSERT INTO {prefix}lifecycle_event_log(event_id,schema_version,producer,event_type,occurred_at,received_at,invocation_id,run_id,payload_json,content_digest) VALUES($1,1,'scheduler',$2,$3,$3,$4,$5,$6,$7) ON CONFLICT(event_id) DO NOTHING RETURNING storage_id", vec![Parameter::Text(id.to_string()),Parameter::Text(kind.into()),Parameter::Time(now),Parameter::Text(format!("scheduler/{run}")),Parameter::Text(run.to_string()),Parameter::Text(payload.to_string()),Parameter::Text(digest.clone())]).await?;
        let cursor = if let Some(row) = rows.first() {
            tx.changes.insert(Change::Run(run));
            row["storage_id"].as_i64()
        } else {
            let existing;
            (tx,existing)=query(tx,"SELECT storage_id FROM {prefix}lifecycle_event_log WHERE event_id=$1 AND content_digest=$2",vec![Parameter::Text(id.to_string()),Parameter::Text(digest)]).await?;
            existing.first().and_then(|row| row["storage_id"].as_i64())
        };
        cursors.push(cursor.ok_or_else(|| {
            ControlError::Invalid("run event conflicts with a durable fact".into())
        })?);
    }
    Ok((tx, cursors))
}

pub(crate) async fn unresponsive(
    tx: ControlTransaction,
    row: Row,
    (run, id): (Uuid, Uuid),
    _: Option<&str>,
) -> Result<ControlTransaction, ControlError> {
    let body = json!({"change":{"run_id":run,"event_id":id,"claim_id":row["worker_instance"],"change":{"kind":"unresponsive"}}});
    let (tx, ids) = append(tx, vec![((run, id), "run_unresponsive", body)]).await?;
    let cursor = ids[0];
    let tx = project_state::<AssetChangeRequest>(
        tx,
        (run, id, cursor),
        Projection::Unresponsive,
        async |tx, _| Ok((tx, false)),
    )
    .await?;
    Ok(query(
        tx,
        "UPDATE {prefix}runs SET last_event_storage_id=$1 WHERE run_id=$2",
        vec![Parameter::Integer(cursor), Parameter::Id(run)],
    )
    .await?
    .0)
}
