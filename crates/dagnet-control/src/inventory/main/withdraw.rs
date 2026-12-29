//! Release the built-in worker on clean shutdown, even if another session has taken over.

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};
use uuid::Uuid;

pub async fn withdraw(store: &ControlStore, session: Uuid) -> Result<(), ControlError> {
    write(store, |tx| async move {
        let (tx, _) = query(
            tx,
            "DELETE FROM {prefix}sandbox_worker_sessions WHERE session_id=$1 AND principal_id IS NULL \
             AND NOT EXISTS (SELECT 1 FROM {prefix}node_resource_leases WHERE session_id=$1)",
            vec![Parameter::Id(session)],
        )
        .await?;
        Ok((tx, ()))
    })
    .await
}
