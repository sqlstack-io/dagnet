use crate::runs::_helpers::lifecycle::retries::unfinished_rows;
use crate::runs::main::retries::unfinished_nodes::unfinished_nodes;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use std::collections::BTreeSet;
use uuid::Uuid;
/// What a member's next attempt builds of an ended attempt: its failed, cancelled and unreached nodes, and those it skipped because of them rather than because of another member. A node that skipped itself finished, as did those it held back.
pub async fn member_unfinished(
    transaction: ControlTransaction,
    run_id: Uuid,
    selection: &BTreeSet<String>,
) -> Result<(ControlTransaction, BTreeSet<String>), ControlError> {
    let (transaction, rows) = unfinished_rows(transaction, run_id).await?;
    Ok((transaction, unfinished_nodes(selection, &rows)))
}
