//! `node_changes_in`: the nodes of the run and of each of its member runs changed since version `since`, by run, oldest run first, in at most four statements however many members it has.

use crate::runs::_helpers::lifecycle::missing_secrets::with_missing_secrets;
use crate::runs::types::{ListedRunNodesFields, NodeChanges, RunHost};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use std::collections::BTreeMap;
use uuid::Uuid;

/// The nodes of the run and of each of its member runs changed since version `since`, by run, oldest run first, in at most four statements however many members it has. Every node row records the storage ID of the event that last changed it, and every run the one that last set its node rows; writes take storage IDs in commit order, so a page that applies each answer to the last holds what a full read would. A `since` older than the run's own node set or newer than its version gets every node, marked full, rather than a delta the page can't apply.
pub async fn node_changes_in<H: RunHost>(
    transaction: ControlTransaction,
    (run_id, since): (Uuid, Option<i64>),
) -> Result<(ControlTransaction, NodeChanges<H::RunNodes>), ControlError> {
    let (transaction, rows) = query(
        transaction,
        "SELECT run_id, last_event_storage_id, node_set_storage_id FROM {prefix}runs \
         WHERE run_id=$1 OR parent_run_id=$1 ORDER BY queued_at, run_id",
        vec![Parameter::Id(run_id)],
    )
    .await?;
    let mut runs: Vec<(Uuid, Option<i64>)> = Vec::with_capacity(rows.len());
    let mut version = 0;
    for row in rows {
        let member: Uuid = serde_json::from_value(row["run_id"].clone())
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        let set = row["node_set_storage_id"].as_i64();
        version = version
            .max(row["last_event_storage_id"].as_i64().unwrap_or(0))
            .max(set.unwrap_or(0));
        runs.push((member, set));
    }
    let own_set = runs
        .iter()
        .find(|(member, _)| *member == run_id)
        .and_then(|(_, set)| *set);
    let since = since.filter(|since| own_set.is_some_and(|set| set <= *since) && *since <= version);
    let (whole, changed): (Vec<Uuid>, Vec<Uuid>) = match since {
        None => (runs.iter().map(|(member, _)| *member).collect(), Vec::new()),
        Some(since) => {
            let (whole, changed): (Vec<&(Uuid, Option<i64>)>, Vec<_>) = runs
                .iter()
                .partition(|(_, set)| set.is_none_or(|set| set > since));
            (
                whole.into_iter().map(|run| run.0).collect(),
                changed.into_iter().map(|run| run.0).collect(),
            )
        }
    };
    let mut by_run: BTreeMap<Uuid, Vec<H::NodeRecord>> = BTreeMap::new();
    let mut transaction = transaction;
    for (members, since) in [(&whole, None), (&changed, since)] {
        if members.is_empty() {
            continue;
        }
        let count = members.len();
        let mut parameters: Vec<Parameter> = members.iter().copied().map(Parameter::Id).collect();
        let changed_since = since.map_or(String::new(), |since| {
            parameters.push(Parameter::Integer(since));
            format!(" AND {{prefix}}run_nodes.changed_storage_id>${}", count + 1)
        });
        let order = transaction.byte_order("node_key");
        let rows;
        (transaction, rows) = query(transaction,
            &format!("SELECT run_id, node_key, status, started_at, ended_at, rows_affected, table_rows, rows_so_far, \
             no_change_reason, materialization, action, error_code, warning_count, skipped_because_of FROM {{prefix}}run_nodes \
             WHERE run_id IN ({}) AND kind IN ({}){changed_since} ORDER BY run_id, {order}",
             Parameter::placeholders(1..=count), H::LISTED_NODE_KINDS),
            parameters).await?;
        for row in rows {
            let member: Uuid = serde_json::from_value(row["run_id"].clone())
                .map_err(|error| ControlError::Invalid(error.to_string()))?;
            by_run.entry(member).or_default().push(decode_row(row)?);
        }
    }
    let mut records = Vec::with_capacity(runs.len());
    for (member, _) in &runs {
        let is_whole = whole.contains(member);
        let nodes = by_run.remove(member).unwrap_or_default();
        if is_whole || !nodes.is_empty() {
            records.push(H::RunNodes::listed(*member, is_whole, nodes));
        }
    }
    let (transaction, runs) = with_missing_secrets::<H::Change, _>(transaction, records).await?;
    Ok((transaction, (version, since.is_none(), runs)))
}
