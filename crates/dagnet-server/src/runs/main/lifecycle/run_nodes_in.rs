//! `run_nodes_in`: the run's nodes, each with the materialization its snapshot gave it when the run was queued and, when a missing secret stopped it, that message.

use crate::runs::_helpers::lifecycle::missing_secrets::with_missing_secrets;
use crate::runs::models::RunNodesRead;
use crate::runs::types::{ListedRunNodesFields, RunHost};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// Apply the requested window to the authorized node read.
pub async fn run_nodes_in<H: RunHost>(
    transaction: ControlTransaction,
    request: impl Into<RunNodesRead>,
) -> Result<(ControlTransaction, Vec<H::NodeRecord>), ControlError> {
    let RunNodesRead(run_id, page) = request.into();
    let order = transaction.byte_order("node_key");
    let window = page.window();
    let (transaction, nodes) = query_records(transaction,
        &format!("SELECT node_key, status, started_at, ended_at, rows_affected, table_rows, rows_so_far, no_change_reason, \
         materialization, action, error_code, warning_count, skipped_because_of FROM {{prefix}}run_nodes WHERE run_id=$1 AND kind IN ({kinds}) ORDER BY {order}{window}", kinds = H::LISTED_NODE_KINDS),
        vec![Parameter::Id(run_id)]).await?;
    let (transaction, mut runs) = with_missing_secrets::<H::Change, _>(
        transaction,
        vec![H::RunNodes::listed(run_id, true, nodes)],
    )
    .await?;
    Ok((
        transaction,
        runs.pop().map(H::RunNodes::into_nodes).unwrap_or_default(),
    ))
}
