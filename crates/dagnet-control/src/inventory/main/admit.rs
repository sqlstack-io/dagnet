//! Decide and reserve in a single writer turn. The caller appends grant events before commit.

use chrono::TimeDelta;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, query_records::query_records};
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

use crate::inventory::_helpers::placement::place;
use crate::inventory::_helpers::waiters::{no_capable_host, ordered, resources};
use crate::inventory::models::{Admission, Allocation, Lease, NodeAttempt, Reading, Unit, Waiter};

pub async fn admit(
    tx: ControlTransaction,
    node: &NodeAttempt<'_>,
    timeout: Option<TimeDelta>,
) -> Result<(ControlTransaction, Admission), ControlError> {
    let now = tx.now;
    let key = vec![
        Parameter::Id(node.run_id),
        Parameter::Text(node.node_key.into()),
        Parameter::Integer(node.attempt),
    ];
    let mut parameters = key.clone();
    parameters.extend([Parameter::Time(now), Parameter::Id(node.claim_id)]);
    let (tx, active) = query(tx,
        "INSERT INTO {prefix}node_resource_waits(run_id,node_key,attempt,requested_at) \
         SELECT r.run_id,n.node_key,$3,$4 FROM {prefix}runs r \
         JOIN {prefix}run_nodes n ON n.run_id=r.run_id \
         WHERE r.run_id=$1 AND n.node_key=$2 AND r.worker_instance=$5 AND r.cancel_requested_at IS NULL \
         AND r.status IN ('launched','running') AND n.status='pending' \
         AND NOT EXISTS (SELECT 1 FROM {prefix}write_claim_waits WHERE run_id=$1 AND node_key=$2) \
         AND NOT EXISTS (SELECT 1 FROM {prefix}node_resource_leases WHERE run_id=$1 AND node_key=$2) \
         ON CONFLICT(run_id,node_key) DO UPDATE SET attempt=excluded.attempt \
         WHERE {prefix}node_resource_waits.attempt=excluded.attempt RETURNING requested_at", parameters).await?;
    if active.is_empty() {
        return Err(ControlError::Invalid(
            "node no longer eligible for placement".into(),
        ));
    }
    let (tx, waiters) = ordered(tx, node).await?;
    let current = &waiters[waiters.len() - 1];
    let requested = current.requested_at;
    let clear =
        "DELETE FROM {prefix}node_resource_waits WHERE run_id=$1 AND node_key=$2 AND attempt=$3";
    let cutoff = timeout.and_then(|limit| now.checked_sub_signed(limit));
    if cutoff.is_some_and(|at| requested <= at) {
        return Ok((query(tx, clear, key).await?.0, Admission::TimedOut));
    }
    let (tx, readings) = query_records::<Reading>(tx,
        "SELECT s.host_id,s.last_seen_at,s.enforcement,u.unit_id,u.kind,u.divisible,u.attributes, \
         u.capacity_microunits,u.memory_bytes,u.live_free_bytes FROM {prefix}sandbox_worker_sessions s \
         JOIN {prefix}sandbox_worker_units u USING(session_id) WHERE s.session_id=$1 AND s.expires_at>$2 ORDER BY u.unit_id",
        vec![Parameter::Id(node.session_id), Parameter::Time(now)]).await?;
    let (tx, result) = reserve(tx, node, &readings, (&waiters, cutoff)).await?;
    let Some((host, leases)) = result else {
        let (tx, missing) = no_capable_host(tx, current, &readings).await?;
        if missing {
            return Ok((query(tx, clear, key).await?.0, Admission::Unplaceable));
        }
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
    readings: &[Reading],
    (queue, cutoff): (&[Waiter], Option<chrono::DateTime<chrono::Utc>>),
) -> Result<(ControlTransaction, Option<(Uuid, Vec<Lease>)>), ControlError> {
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
    let Some(grants) = available(readings, &held, queue, cutoff)? else {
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
    cutoff: Option<chrono::DateTime<chrono::Utc>>,
) -> Result<Option<Vec<Allocation>>, ControlError> {
    let total: Vec<&Unit> = readings.iter().map(|r| &r.unit).collect();
    let mut free: Vec<(Unit, usize)> = total.iter().map(|unit| ((*unit).clone(), 0)).collect();
    for ((unit, count), original) in free.iter_mut().zip(&total) {
        for grant in held
            .iter()
            .filter(|lease| lease.unit_id == original.unit_id)
        {
            *count += 1;
            unit.charge(*count, (grant.amount_microunits, grant.memory_bytes));
        }
        if let Some(live) = unit.live_free_bytes {
            unit.memory_bytes = unit.memory_bytes.min(live);
        }
    }
    for (index, waiter) in queue.iter().enumerate() {
        if cutoff.is_some_and(|at| waiter.requested_at <= at) {
            continue;
        }
        let request = &resources(waiter)?;
        let units: Vec<_> = free.iter().map(|(unit, _)| unit).collect();
        if index + 1 == queue.len() {
            return Ok(place(request, &units));
        }
        if let Some(parts) = place(request, &units).or_else(|| place(request, &total)) {
            for part in parts {
                if let Some((unit, count)) =
                    free.iter_mut().find(|(u, _)| u.unit_id == part.unit_id)
                {
                    *count += 1;
                    unit.charge(*count, (part.amount_microunits, part.memory_bytes));
                }
            }
        }
    }
    Ok(None)
}
