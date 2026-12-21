//! Count each unplaced task once per requested kind within the caller's pool.

use crate::resources::_helpers::records::decode;
use crate::resources::models::TaskRequest;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{begin::begin, commit::commit, query::query};
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use std::collections::BTreeMap;

pub async fn pending_demand(
    store: &ControlStore,
    pool: &str,
) -> Result<BTreeMap<String, u64>, ControlError> {
    let tx = begin(store, TransactionMode::Read).await?;
    let now = tx.now.timestamp_millis();
    let (tx, rows) = query(tx,
        "SELECT request FROM {prefix}tasks t WHERE t.pool=$1 AND t.finished_ms IS NULL \
         AND t.deadline_ms>$2 AND NOT EXISTS (SELECT 1 FROM {prefix}resource_leases l \
         JOIN {prefix}resource_pools p USING(worker_id) WHERE l.task_id=t.task_id AND p.expires_ms>$2)",
        vec![Parameter::Text(pool.into()),Parameter::Integer(now)]).await?;
    commit(tx).await?;
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for row in rows {
        let task: TaskRequest = decode(&row["request"])?;
        for kind in task.resources.into_keys() {
            *counts.entry(kind).or_default() += 1;
        }
    }
    Ok(counts)
}
