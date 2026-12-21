//! Fit each device kind separately, without committing a partial allocation.

use crate::resources::constants::WHOLE;
use crate::resources::models::{Demand, Grant, ResourceUnit, TaskRequest};

pub(in crate::resources) fn place(
    units: &[ResourceUnit],
    active: &[Grant],
    task: &TaskRequest,
    potential: bool,
) -> Option<Vec<Grant>> {
    let mut grants: Vec<Grant> = Vec::new();
    for (kind, demand) in &task.resources {
        if demand.amount_micros == 0 {
            return None;
        }
        let mut candidates: Vec<_> = Vec::new();
        for unit in units {
            if unit.kind != *kind {
                continue;
            }
            if let Some(amount) = free(unit, active, demand, potential) {
                candidates.push((amount, &unit.unit_id, unit));
            }
        }
        candidates.sort_by_key(|(amount, id, _)| (*amount, *id));
        let fraction = demand.amount_micros % WHOLE;
        let mut whole = demand.amount_micros / WHOLE;
        if fraction > 0 {
            let index = candidates
                .iter()
                .enumerate()
                .filter(|(_, (amount, _, unit))| unit.divisible && *amount >= fraction)
                .min_by_key(|(_, (amount, _, _))| amount % WHOLE < fraction)?
                .0;
            let (amount, id, _) = candidates.remove(index);
            let count = whole.min((amount - fraction) / WHOLE);
            grants.push(Grant {
                unit_id: id.clone(),
                amount_micros: count * WHOLE + fraction,
                memory_bytes: demand.memory_bytes,
            });
            whole -= count;
        }
        for (amount, id, _) in candidates.into_iter().rev() {
            if whole == 0 {
                break;
            }
            let count = whole.min(amount / WHOLE);
            if count == 0 {
                break;
            }
            grants.push(Grant {
                unit_id: id.clone(),
                amount_micros: count * WHOLE,
                memory_bytes: demand.memory_bytes,
            });
            whole -= count;
        }
        if whole != 0 {
            return None;
        }
    }
    (!grants.is_empty()).then_some(grants)
}

fn free(unit: &ResourceUnit, active: &[Grant], demand: &Demand, potential: bool) -> Option<u64> {
    for (name, allowed) in &demand.attributes {
        if !allowed.contains(unit.attributes.get(name)?) {
            return None;
        }
    }
    let mut capacity = unit.capacity_micros;
    let mut memory = unit.memory_bytes;
    let mut shares = unit.max_shares.unwrap_or(u32::MAX);
    for grant in active.iter().filter(|g| g.unit_id == unit.unit_id) {
        capacity = capacity.checked_sub(grant.amount_micros)?;
        memory = memory.checked_sub(grant.memory_bytes)?;
        shares = shares.checked_sub(1)?;
    }
    if !potential {
        memory = memory.min(unit.live_free_bytes.unwrap_or(memory));
    }
    (shares > 0 && capacity > 0 && memory >= demand.memory_bytes).then_some(capacity)
}
