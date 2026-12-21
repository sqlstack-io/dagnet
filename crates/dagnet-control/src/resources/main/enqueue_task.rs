//! Reject impossible requests against advertised capacity before assigning a position.

use crate::resources::_helpers::{
    placement::place,
    records::{decode, encode},
};
use crate::resources::models::{QueuedTask, ResourceUnit};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};

pub async fn enqueue_task(store: &ControlStore, task: &QueuedTask) -> Result<(), ControlError> {
    write(store, |tx| async move {
        let now = tx.now.timestamp_millis();
        let (tx, rows) = query(
            tx,
            "SELECT units FROM {prefix}resource_pools \
             JOIN {prefix}resource_units USING(worker_id) \
             WHERE pool=$1 AND expires_ms>$2",
            vec![Parameter::Text(task.pool.clone()), Parameter::Integer(now)],
        )
        .await?;
        for row in rows {
            let units: Vec<ResourceUnit> = decode(&row["units"])?;
            if place(&units, &[], &task.request, true).is_none() {
                continue;
            }
            let (tx, _) = query(
                tx,
                "INSERT INTO {prefix}tasks(task_id,pool,position,deadline_ms,request) \
             SELECT $1,$2,COALESCE(MAX(position),0)+1,$3,$4 FROM {prefix}tasks",
                vec![
                    Parameter::Text(task.task_id.to_string()),
                    Parameter::Text(task.pool.clone()),
                    Parameter::Integer(now + i64::from(task.placement_timeout_ms)),
                    encode(&task.request)?,
                ],
            )
            .await?;
            return Ok((tx, ()));
        }
        Err(ControlError::Invalid(format!(
            "No worker in {} can place {}",
            task.pool, task.request.node
        )))
    })
    .await
}
