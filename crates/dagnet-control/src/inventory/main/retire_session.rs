//! Rejoining must wait for the scheduler to fence every claim, including unsized runs.

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

pub async fn retire_session(
    tx: ControlTransaction,
    host: Uuid,
) -> Result<ControlTransaction, ControlError> {
    let now = tx.now;
    let (tx, _) = query(
        tx,
        "DELETE FROM {prefix}sandbox_worker_sessions WHERE host_id=$1 AND expires_at<=$2 \
         AND NOT EXISTS (SELECT 1 FROM {prefix}node_resource_leases l \
         WHERE l.session_id={prefix}sandbox_worker_sessions.session_id) \
         AND NOT EXISTS (SELECT 1 FROM {prefix}runs r \
         WHERE r.sandbox_worker_session_id={prefix}sandbox_worker_sessions.session_id)",
        vec![Parameter::Id(host), Parameter::Time(now)],
    )
    .await?;
    Ok(tx)
}
