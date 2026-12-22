//! Publish a staged snapshot in the same transaction as its host's header and declarations.

use uuid::Uuid;

use crate::snapshots::_helpers::generations::publish;
use crate::snapshots::models::StagedSnapshot;
use crate::store::errors::ControlError;
use crate::store::models::ControlTransaction;
/// Repair bodies collected during staging, store the difference and advance the current pointer.
pub async fn store_snapshot(
    transaction: ControlTransaction,
    snapshot_id: Uuid,
    staged: StagedSnapshot<'_>,
) -> Result<ControlTransaction, ControlError> {
    publish(transaction, snapshot_id, staged, None).await
}
