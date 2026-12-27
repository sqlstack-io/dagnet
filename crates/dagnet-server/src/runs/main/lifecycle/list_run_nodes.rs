//! Node outcomes are scoped to one frozen run, independently of current code snapshots.

use uuid::Uuid;

use crate::runs::main::lifecycle::run_nodes_in::run_nodes_in;
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

/// The API authorizes visibility of the run before reading its nodes.
pub async fn list_run_nodes<H: RunHost>(
    store: &ControlStore,
    run_id: Uuid,
) -> Result<Vec<H::NodeRecord>, ControlError> {
    let transaction = begin(store, TransactionMode::Read).await?;
    let (transaction, nodes) = run_nodes_in::<H>(transaction, run_id).await?;
    commit(transaction).await?;
    Ok(nodes)
}
