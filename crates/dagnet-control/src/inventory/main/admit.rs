//! Decide and reserve in a single writer turn. The caller appends grant events before commit.

use chrono::TimeDelta;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{
    decompress::decompress, query::query, query_records::query_records,
};
use dagnet_store::store::models::{ControlTransaction, Parameter};
use serde_json::Value;
use uuid::Uuid;

use crate::inventory::_helpers::placement::place;
use crate::inventory::models::{Admission, Allocation, Lease, NodeAttempt, Reading, Unit, Waiter};

pub async fn admit(
    tx: ControlTransaction,
    node: &NodeAttempt<'_>,
    timeout: TimeDelta,
) -> Result<(ControlTransaction, Admission), ControlError> {
    let now = tx.now;
    let key = vec![
        Parameter::Id(node.run_id),
        Parameter::Text(node.node_key.into()),
        Parameter::Integer(node.attempt),
    ];
    let mut parameters = key.clone();
    parameters.extend([
        Parameter::Time(now),
        Parameter::Id(node.claim_id),
        Parameter::Id(node.session_id),
    ]);
    let (tx, active) = query(tx,
        "INSERT INTO {prefix}node_resource_waits(run_id,node_key,attempt,requested_at) \
         SELECT r.run_id,n.node_key,$3,$4 FROM {prefix}runs r \
         JOIN {prefix}run_nodes n ON n.run_id=r.run_id \
         JOIN {prefix}sandbox_worker_sessions s ON s.session_id=$6 AND s.expires_at>$4 \
         WHERE r.run_id=$1 AND n.node_key=$2 AND r.worker_instance=$5 AND r.cancel_requested_at IS NULL \
         AND r.status IN ('launched','running') AND n.status='pending' \
         AND (s.location_id IS NULL OR (s.location_id=r.location_id AND s.target=r.target)) \
         AND NOT EXISTS (SELECT 1 FROM {prefix}write_claim_waits WHERE run_id=$1 AND node_key=$2) \
         AND NOT EXISTS (SELECT 1 FROM {prefix}node_resource_leases WHERE run_id=$1 AND node_key=$2) \
         ON CONFLICT(run_id,node_key) DO UPDATE SET attempt=excluded.attempt \
         WHERE {prefix}node_resource_waits.attempt=excluded.attempt RETURNING requested_at", parameters).await?;
    if active.is_empty() {
        return Err(ControlError::Invalid(
            "node no longer eligible for placement".into(),
        ));
    }
    let body = tx.hex_column("d.body");
    let (tx, waiters) = query_records::<Waiter>(tx, &format!(
        "SELECT w.run_id,w.node_key,w.requested_at,{body} AS body FROM {{prefix}}node_resource_waits w \
         JOIN {{prefix}}runs r ON r.run_id=w.run_id \
         JOIN {{prefix}}snapshot_nodes n ON n.snapshot_id=r.snapshot_id AND n.node_key=w.node_key \
         JOIN {{prefix}}node_definitions d ON d.node_hash=n.node_hash \
         JOIN {{prefix}}sandbox_worker_sessions s ON s.session_id=$1 \
         WHERE r.cancel_requested_at IS NULL AND r.status IN ('launched','running') \
         AND (s.location_id IS NULL OR (s.location_id=r.location_id AND s.target=r.target)) \
         ORDER BY r.priority DESC,r.queued_at,r.run_id,w.requested_at,w.node_key"),
        vec![Parameter::Id(node.session_id)]).await?;
    let rank = waiters
        .iter()
        .position(|w| w.run_id == node.run_id && w.node_key == node.node_key)
        .ok_or_else(|| ControlError::Invalid("missing node declaration".into()))?;
    let requested = waiters[rank].requested_at;
    let clear =
        "DELETE FROM {prefix}node_resource_waits WHERE run_id=$1 AND node_key=$2 AND attempt=$3";
    if now - requested >= timeout {
        return Ok((query(tx, clear, key).await?.0, Admission::TimedOut));
    }
    let (tx, result) = reserve(tx, node, &waiters[..=rank], now - timeout).await?;
    let Some((host, leases)) = result else {
        return Ok((tx, Admission::Waiting(requested)));
    };
    Ok((
        query(tx, clear, key).await?.0,
        Admission::Granted(host, leases),
    ))
}

async fn reserve(
    tx: ControlTransaction,
    node: &NodeAttempt<'_>,
    queue: &[Waiter],
    cutoff: chrono::DateTime<chrono::Utc>,
) -> Result<(ControlTransaction, Option<(Uuid, Vec<Lease>)>), ControlError> {
    let (tx, readings) = query_records::<Reading>(tx,
        "SELECT s.host_id,s.last_seen_at,s.enforcement,u.unit_id,u.kind,u.divisible,u.attributes, \
         u.capacity_microunits,u.memory_bytes,u.live_free_bytes FROM {prefix}sandbox_worker_sessions s \
         JOIN {prefix}sandbox_worker_units u USING(session_id) WHERE s.session_id=$1 ORDER BY u.unit_id",
        vec![Parameter::Id(node.session_id)]).await?;
    let Some(first) = readings.first() else {
        return Ok((tx, None));
    };
    let host = first.host_id;
    let expires = first.last_seen_at
        + TimeDelta::seconds(crate::inventory::constants::SESSION_TTL.as_secs() as i64);
    let (mut tx, held) = query_records::<Lease>(
        tx,
        "SELECT lease_id,node_key,attempt,unit_id,amount_microunits,memory_bytes,expires_at \
         FROM {prefix}node_resource_leases WHERE session_id=$1",
        vec![Parameter::Id(node.session_id)],
    )
    .await?;
    let Some(grants) = available(&readings, &held, queue, cutoff)? else {
        return Ok((tx, None));
    };
    let mut leases: Vec<Lease> = Vec::new();
    for Allocation {
        unit_id,
        amount_microunits: amount,
        memory_bytes: memory,
    } in grants
    {
        let id = Uuid::now_v7();
        let values = vec![
            Parameter::Id(node.run_id),
            Parameter::Text(node.node_key.into()),
            Parameter::Integer(node.attempt),
            Parameter::Id(id),
            Parameter::Id(node.session_id),
            Parameter::Text(unit_id.clone()),
            Parameter::Integer(amount),
            Parameter::Integer(memory),
            Parameter::Time(expires),
        ];
        (tx,_) = query(tx,"INSERT INTO {prefix}node_resource_leases(run_id,node_key,attempt,lease_id,session_id,unit_id,amount_microunits,memory_bytes,expires_at) \
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)",values).await?;
        leases.push(Lease {
            lease_id: id,
            node_key: node.node_key.into(),
            attempt: node.attempt,
            unit_id,
            amount_microunits: amount,
            memory_bytes: memory,
            expires_at: expires,
        });
    }
    Ok((tx, Some((host, leases))))
}

/// Count expired grants until the old process stops and protect earlier waiters' shares of busy units.
fn available(
    readings: &[Reading],
    held: &[Lease],
    queue: &[Waiter],
    cutoff: chrono::DateTime<chrono::Utc>,
) -> Result<Option<Vec<Allocation>>, ControlError> {
    let total: Vec<&Unit> = readings.iter().map(|r| &r.unit).collect();
    let mut free: Vec<Unit> = total.iter().map(|unit| (*unit).clone()).collect();
    for unit in &mut free {
        for grant in held.iter().filter(|lease| lease.unit_id == unit.unit_id) {
            unit.capacity_microunits = (unit.capacity_microunits - grant.amount_microunits).max(0);
            unit.memory_bytes = (unit.memory_bytes - grant.memory_bytes).max(0);
        }
        if let Some(live) = unit.live_free_bytes {
            unit.memory_bytes = unit.memory_bytes.min(live);
        }
    }
    for (index, waiter) in queue.iter().enumerate() {
        if waiter.requested_at <= cutoff {
            continue;
        }
        let node: Value = serde_json::from_slice(&decompress(&waiter.body)?)
            .map_err(|error| ControlError::Schema(error.to_string()))?;
        let request = &node["definition"]["resources"];
        let units: Vec<_> = free.iter().collect();
        if index + 1 == queue.len() {
            return Ok(place(request, &units));
        }
        if let Some(parts) = place(request, &units).or_else(|| place(request, &total)) {
            for part in parts {
                if let Some(unit) = free.iter_mut().find(|u| u.unit_id == part.unit_id) {
                    unit.capacity_microunits =
                        (unit.capacity_microunits - part.amount_microunits).max(0);
                    unit.memory_bytes = (unit.memory_bytes - part.memory_bytes).max(0);
                }
            }
        }
    }
    Ok(None)
}
