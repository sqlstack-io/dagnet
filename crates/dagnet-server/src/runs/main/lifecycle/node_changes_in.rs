//! Unpaged node updates for hosts reading within a transaction.

use crate::runs::_helpers::lifecycle::node_page::node_page_in;
use crate::runs::types::{NodeChanges, RunHost};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use uuid::Uuid;

/// Return the current version, whether to replace the family and each member's nodes.
pub async fn node_changes_in<H: RunHost>(
    transaction: ControlTransaction,
    (run_id, since): (Uuid, Option<i64>),
) -> Result<(ControlTransaction, NodeChanges<H::RunNodes>), ControlError> {
    let (transaction, page) = node_page_in::<H>(transaction, (run_id, since.into())).await?;
    Ok((transaction, (page.version, page.full, page.runs)))
}
