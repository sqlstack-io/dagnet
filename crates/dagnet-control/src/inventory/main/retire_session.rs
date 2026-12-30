//! Rejoining must wait for the scheduler to fence every claim, including unsized runs.

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

/// Replace one host on rejoin, or prune unreferenced sessions seven days after expiry.
pub async fn retire_session(
    tx: ControlTransaction,
    host: Option<Uuid>,
) -> Result<ControlTransaction, ControlError> {
    let cutoff = if host.is_some() {
        tx.now
    } else {
        tx.now - chrono::TimeDelta::days(7)
    };
    let (tx, _) = query(
        tx,
        "DELETE FROM {prefix}sandbox_worker_sessions WHERE (host_id=$1 OR $1 IS NULL) AND expires_at<=$2 \
         AND NOT EXISTS (SELECT 1 FROM {prefix}node_resource_leases l \
         WHERE l.session_id={prefix}sandbox_worker_sessions.session_id) \
         AND NOT EXISTS (SELECT 1 FROM {prefix}runs r \
         WHERE r.sandbox_worker_session_id={prefix}sandbox_worker_sessions.session_id)",
        vec![Parameter::OptionalId(host), Parameter::Time(cutoff)],
    )
    .await?;
    Ok(tx)
}
