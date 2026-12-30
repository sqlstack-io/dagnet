//! Placement always uses live units, even when Status shows offline hosts.

use uuid::Uuid;

use crate::inventory::models::Reading;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

pub async fn capacity(
    transaction: ControlTransaction,
    scope: (Uuid, &str),
) -> Result<(ControlTransaction, Vec<Reading>), ControlError> {
    crate::inventory::main::worker_readings::worker_readings(transaction, scope, false).await
}
