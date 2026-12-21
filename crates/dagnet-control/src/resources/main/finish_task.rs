//! Only the current live lease may finish a task and return its capacity.

use crate::resources::models::ClaimedTask;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};

pub async fn finish_task(
    store: &ControlStore,
    (claim, pool): (&ClaimedTask, &str),
) -> Result<(), ControlError> {
    write(store, |tx| async move {
        let now = tx.now.timestamp_millis();
        let (tx, rows) = query(
            tx,
            "DELETE FROM {prefix}resource_leases \
             WHERE task_id=$1 AND worker_id=$2 AND lease_id=$3 \
             AND EXISTS (SELECT 1 FROM {prefix}resource_pools \
             WHERE worker_id=$2 AND expires_ms>$4 AND pool=$5) \
             RETURNING task_id",
            vec![
                Parameter::Text(claim.task_id.to_string()),
                Parameter::Text(claim.worker_id.to_string()),
                Parameter::Text(claim.lease_id.to_string()),
                Parameter::Integer(now),
                Parameter::Text(pool.into()),
            ],
        )
        .await?;
        if rows.is_empty() {
            return Err(ControlError::Fenced(None));
        }
        let (tx, _) = query(
            tx,
            "UPDATE {prefix}tasks SET finished_ms=$1 \
             WHERE task_id=$2",
            vec![
                Parameter::Integer(now),
                Parameter::Text(claim.task_id.to_string()),
            ],
        )
        .await?;
        Ok((tx, ()))
    })
    .await
}
