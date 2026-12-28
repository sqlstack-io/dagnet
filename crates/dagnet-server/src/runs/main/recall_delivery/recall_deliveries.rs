//! The task process invocations of a location target's finished runs, and the scheduler's decisions about them, that the server still holds, for the location to copy into the target's Recall store.

use uuid::Uuid;

use crate::runs::main::recall_delivery::recall_deliveries_in::recall_deliveries_in;
use crate::runs::models::{RecallDeliveryRunsPage, RecallDeliveryWindow};
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

/// One page of the runs in `window`, oldest first, each run's scheduler decisions after its task process's invocations, and where the next page starts.
pub async fn recall_deliveries<H: RunHost>(
    store: &ControlStore,
    scope: (Uuid, &str),
    window: &RecallDeliveryWindow,
) -> Result<RecallDeliveryRunsPage, ControlError> {
    let transaction = begin(store, TransactionMode::Read).await?;
    let (transaction, page) = recall_deliveries_in::<H>(transaction, scope, window).await?;
    commit(transaction).await?;
    Ok(page)
}
