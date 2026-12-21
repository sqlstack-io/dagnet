//! Fence this incarnation only when no claim still depends on its heartbeat.

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};
use uuid::Uuid;

pub async fn deregister_worker(
    store: &ControlStore,
    (id, pool): (Uuid, &str),
) -> Result<(), ControlError> {
    write(store, |tx| async move {
        let now = tx.now.timestamp_millis();
        let (tx, rows) = query(tx,
            "UPDATE {prefix}resource_pools SET expires_ms=$3 WHERE worker_id=$1 AND pool=$2 \
             AND expires_ms>$3 AND NOT EXISTS (SELECT 1 FROM {prefix}resource_leases WHERE worker_id=$1) RETURNING worker_id",
            vec![Parameter::Text(id.to_string()),Parameter::Text(pool.into()),Parameter::Integer(now)]).await?;
        if rows.is_empty() {
            return Err(ControlError::Fenced(None));
        }
        Ok((tx, ()))
    }).await
}
