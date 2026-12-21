//! Read capacity, account for all live grants and reserve one task under one writer lock.

use crate::resources::_helpers::records::{decode, encode};
use crate::resources::main::_next_grant::next_grant;
use crate::resources::models::{ClaimedTask, Grant, Heartbeat, TaskRequest};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};
use uuid::Uuid;

pub async fn claim_task(
    store: &ControlStore,
    (worker_id, pool): (Uuid, &str),
) -> Result<Option<ClaimedTask>, ControlError> {
    write(store, |tx| async move {
        let now = tx.now.timestamp_millis();
        let worker = worker_id.to_string();
        let (tx, rows) = query(
            tx,
            "SELECT units FROM {prefix}resource_pools \
             JOIN {prefix}resource_units USING(worker_id) \
             WHERE worker_id=$1 AND expires_ms>$2 AND pool=$3",
            vec![
                Parameter::Text(worker.clone()),
                Parameter::Integer(now),
                Parameter::Text(pool.into()),
            ],
        )
        .await?;
        let row = rows.first().ok_or(ControlError::Fenced(None))?;
        let report: Heartbeat = decode(&row["units"])?;
        let (tx, _) = query(
            tx,
            "DELETE FROM {prefix}resource_leases \
             WHERE worker_id IN (SELECT worker_id FROM {prefix}resource_pools \
             WHERE expires_ms<=$1)",
            vec![Parameter::Integer(now)],
        )
        .await?;
        let (tx, rows) = query(
            tx,
            "SELECT grants FROM {prefix}resource_leases \
             WHERE worker_id=$1",
            vec![Parameter::Text(worker.clone())],
        )
        .await?;
        let mut active: Vec<Grant> = Vec::new();
        for row in rows {
            active.extend(decode::<Vec<Grant>>(&row["grants"])?);
        }
        let (tx, rows) = query(
            tx,
            "SELECT task_id,request FROM {prefix}tasks t \
             WHERE pool=(SELECT pool FROM {prefix}resource_pools \
             WHERE worker_id=$1) \
             AND finished_ms IS NULL AND deadline_ms>$2 \
             AND NOT EXISTS (SELECT 1 FROM {prefix}resource_leases l \
             WHERE l.task_id=t.task_id) \
             ORDER BY position",
            vec![Parameter::Text(worker.clone()), Parameter::Integer(now)],
        )
        .await?;
        let mut tasks: Vec<TaskRequest> = Vec::new();
        let mut ids: Vec<serde_json::Value> = Vec::new();
        for row in rows {
            let request = decode(&row["request"])?;
            if report.supports(&request) {
                tasks.push(request);
                ids.push(row["task_id"].clone());
            }
        }
        let Some((index, grants)) = next_grant(&report.units, &active, &tasks) else {
            return Ok((tx, None));
        };
        let task_id: Uuid = serde_json::from_value(ids.swap_remove(index))
            .map_err(|e| ControlError::Invalid(e.to_string()))?;
        let lease_id = Uuid::now_v7();
        let (tx, _) = query(
            tx,
            "INSERT INTO {prefix}resource_leases(task_id,lease_id,worker_id,grants) \
             VALUES($1,$2,$3,$4)",
            vec![
                Parameter::Text(task_id.to_string()),
                Parameter::Text(lease_id.to_string()),
                Parameter::Text(worker),
                encode(&grants)?,
            ],
        )
        .await?;
        Ok((
            tx,
            Some(ClaimedTask {
                task_id,
                lease_id,
                worker_id,
                node: tasks[index].node.clone(),
                invocation: tasks[index].invocation.clone(),
                grants,
            }),
        ))
    })
    .await
}
