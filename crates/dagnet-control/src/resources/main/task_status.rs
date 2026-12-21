//! Placement deadlines stop waiting, never a running task with a live lease.

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{begin::begin, commit::commit, query::query};
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use uuid::Uuid;

pub async fn task_status(
    store: &ControlStore,
    (task_id, pool): (Uuid, &str),
) -> Result<Option<String>, ControlError> {
    let tx = begin(store, TransactionMode::Read).await?;
    let now = tx.now.timestamp_millis();
    let (tx, rows) = query(
        tx,
        "SELECT CASE WHEN t.finished_ms IS NOT NULL THEN t.outcome \
         WHEN p.expires_ms>$3 THEN 'running' \
         WHEN t.deadline_ms<=$3 THEN 'timed_out' ELSE 'waiting' END AS status \
         FROM {prefix}tasks t LEFT JOIN {prefix}resource_leases l USING(task_id) \
         LEFT JOIN {prefix}resource_pools p USING(worker_id) \
         WHERE t.task_id=$1 AND t.pool=$2",
        vec![
            Parameter::Text(task_id.to_string()),
            Parameter::Text(pool.into()),
            Parameter::Integer(now),
        ],
    )
    .await?;
    commit(tx).await?;
    Ok(rows
        .first()
        .and_then(|row| row["status"].as_str())
        .map(str::to_owned))
}
