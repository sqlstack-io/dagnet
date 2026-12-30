//! Load pending requests from the run's pinned definitions in scheduler order.
use crate::inventory::models::{NodeAttempt, Reading, Waiter};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{decompress::decompress, query_records::query_records};
use dagnet_store::store::models::{ControlTransaction, Parameter};
use serde_json::Value;

/// A pinned process cannot borrow another host's device. Ignore current usage here.
pub(crate) async fn no_capable_host(
    tx: ControlTransaction,
    current: &Waiter,
    readings: &[Reading],
) -> Result<(ControlTransaction, bool), ControlError> {
    use crate::inventory::main::{capacity::capacity, unplaceable::unplaceable};
    if current.sandbox_worker_session_id.is_some() {
        let total: Vec<_> = readings.iter().map(|r| &r.unit).collect();
        return Ok((
            tx,
            super::placement::place(&resources(current)?, &total).is_none(),
        ));
    }
    let (tx, live) = capacity(tx, (current.location_id, &current.target)).await?;
    let requests =
        std::collections::BTreeMap::from([(current.node_key.clone(), resources(current)?)]);
    Ok((tx, !unplaceable(&requests, &live).is_empty()))
}

pub(crate) async fn ordered(
    tx: ControlTransaction,
    node: &NodeAttempt<'_>,
) -> Result<(ControlTransaction, Vec<Waiter>), ControlError> {
    let body = tx.hex_column("d.body");
    let (tx, mut waiters) = query_records::<Waiter>(tx, &format!(
        "SELECT w.run_id,r.sandbox_worker_session_id,r.location_id,r.target,w.node_key,w.requested_at,{body} AS body FROM {{prefix}}node_resource_waits w \
         JOIN {{prefix}}runs r ON r.run_id=w.run_id \
         JOIN {{prefix}}snapshot_nodes n ON n.snapshot_id=r.snapshot_id AND n.node_key=w.node_key \
         JOIN {{prefix}}node_definitions d ON d.node_hash=n.node_hash \
         JOIN {{prefix}}runs owner ON owner.run_id=$2 \
         LEFT JOIN {{prefix}}sandbox_worker_sessions s ON s.session_id=$1 \
         WHERE r.cancel_requested_at IS NULL AND r.status IN ('launched','running') \
         AND (r.sandbox_worker_session_id=owner.sandbox_worker_session_id OR \
              (r.sandbox_worker_session_id IS NULL AND owner.sandbox_worker_session_id IS NULL)) \
         AND (s.location_id IS NULL OR (s.location_id=r.location_id AND s.target=r.target)) \
         ORDER BY r.priority DESC,r.queued_at,r.run_id,w.requested_at,w.node_key"),
        vec![Parameter::Id(node.session_id), Parameter::Id(node.run_id)]).await?;
    let rank = waiters
        .iter()
        .position(|w| w.run_id == node.run_id && w.node_key == node.node_key)
        .ok_or_else(|| ControlError::Invalid("missing node declaration".into()))?;
    waiters.truncate(rank + 1);
    Ok((tx, waiters))
}

pub(crate) fn resources(waiter: &Waiter) -> Result<Value, ControlError> {
    let mut node: Value = serde_json::from_slice(&decompress(&waiter.body)?)
        .map_err(|error| ControlError::Schema(error.to_string()))?;
    node.get_mut("definition")
        .and_then(|d| d.get_mut("resources"))
        .filter(|r| r.is_object())
        .map(Value::take)
        .ok_or_else(|| ControlError::Invalid("node has no resource request".into()))
}
