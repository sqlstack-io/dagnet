//! Read the latest result per node across generations of this name, never another branch.
use crate::scheduler::_helpers::asset::manual::{asset_node_rows, decode_asset_nodes};
use crate::scheduler::_helpers::asset::node_host::DECIDED_NODES;
use crate::scheduler::models::{AssetNode, AssetNodeState, DecidedNode};
use dagnet_store::snapshots::models::Target;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{commit::commit, query_records::query_records};
use dagnet_store::store::models::{ControlTransaction, Parameter};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

pub(crate) async fn named_catalog(
    tx: ControlTransaction,
    snapshot_id: Uuid,
    (target, name): (&Target, &str),
) -> Result<(Vec<AssetNode>, BTreeMap<String, AssetNodeState>), ControlError> {
    let (tx, rows) = asset_node_rows(tx, snapshot_id).await?;
    let (tx, outcomes) = query_records::<DecidedNode>(
        tx,
        &format!("WITH decided AS ({DECIDED_NODES}), ranked AS (SELECT decided.*, \
            ROW_NUMBER() OVER (PARTITION BY node_key ORDER BY storage_id DESC) AS recency FROM decided) \
            SELECT node_key, status, run_id, ended_at, storage_id, definition_hash FROM ranked WHERE recency=1"),
        vec![Parameter::Id(target.location_id), Parameter::Text(target.target.clone()),
             Parameter::Integer(0), Parameter::Text(name.into())],
    ).await?;
    commit(tx).await?;
    let nodes = decode_asset_nodes(rows)?;
    let listed: HashSet<_> = nodes.iter().map(|node| node.key.as_str()).collect();
    let states: BTreeMap<_, _> = outcomes
        .into_iter()
        .filter(|outcome| listed.contains(outcome.node_key.as_str()))
        .map(|outcome| (outcome.node_key, outcome.state))
        .collect();
    Ok((nodes, states))
}
