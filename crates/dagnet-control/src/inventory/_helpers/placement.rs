//! Plan uses total units; admission supplies the unreserved portion of each unit.

use std::collections::BTreeMap;

use crate::inventory::constants::WHOLE;
use crate::inventory::models::{Allocation, Unit};
use serde_json::Value;

impl Unit {
    pub(crate) fn charge(&mut self, count: usize, (amount, memory): (i64, i64)) {
        self.capacity_microunits = (self.capacity_microunits - amount).max(0);
        self.memory_bytes = (self.memory_bytes - memory).max(0);
        if self.kind == crate::inventory::constants::GPU
            && self.divisible
            && let Some(limit) = self.attributes.get("max_shares_per_gpu")
            && count >= limit.parse::<usize>().unwrap_or(0)
        {
            self.capacity_microunits = 0;
        }
    }
}

pub(crate) fn sharing_problem(request: &Value) -> Option<&'static str> {
    let amount = micros(request.get("gpu")?)?;
    if amount % WHOLE == 0 {
        return None;
    }
    if amount > WHOLE {
        return Some(
            "A shared request must fit on one GPU. Request at most gpu=1 or use whole GPUs.",
        );
    }
    if amount % (WHOLE / 100) != 0 {
        return Some("GPU sharing requires a whole percentage, such as gpu=0.25.");
    }
    match bytes(request.get("gpu_memory")) {
        Some(0) => Some("A fractional gpu request requires gpu_memory."),
        Some(n) if n % (1 << 20) == 0 => None,
        _ => Some("Shared GPU memory must be a whole number of MiB, such as gpu_memory=\"512Mi\"."),
    }
}

pub(crate) fn place(request: &Value, units: &[&Unit]) -> Option<Vec<Allocation>> {
    if sharing_problem(request).is_some() {
        return None;
    }
    let mut amounts: BTreeMap<&str, Option<i64>> = BTreeMap::new();
    if request.get("cpu").is_some() || request.get("memory").is_some() {
        amounts.insert("cpu", request.get("cpu").map_or(Some(0), micros));
    }
    if let Some(gpu) = request.get("gpu") {
        amounts.insert("gpu", micros(gpu));
    }
    if let Some(extra) = request["extra"].as_object() {
        for (kind, amount) in extra {
            amounts.insert(kind.as_str(), micros(amount));
        }
    }
    let mut allocations: Vec<Allocation> = Vec::new();
    for (kind, amount) in amounts {
        let memory = match kind {
            "cpu" => bytes(request.get("memory")),
            "gpu" => bytes(request.get("gpu_memory")),
            _ => Some(0),
        }?;
        allocations = allocate(
            units,
            (kind, amount?, memory),
            &request["selector"],
            allocations,
        )?;
    }
    (!allocations.is_empty()).then_some(allocations)
}

/// Prefer a fractional tail that does not consume a whole slot.
fn allocate(
    units: &[&Unit],
    (kind, amount, memory): (&str, i64, i64),
    selector: &Value,
    mut allocations: Vec<Allocation>,
) -> Option<Vec<Allocation>> {
    let eligible = units.iter().copied().filter(|unit| {
        unit.kind == kind && unit.memory_bytes >= memory && matches_selector(unit, selector)
    });
    let fraction = amount % WHOLE;
    let tail = if fraction > 0 {
        Some(
            eligible
                .clone()
                .filter(|unit| unit.divisible && unit.capacity_microunits >= fraction)
                .min_by_key(|unit| unit.capacity_microunits % WHOLE < fraction)?
                .unit_id
                .as_str(),
        )
    } else {
        None
    };
    let mut remaining = amount;
    for unit in eligible {
        let part = if tail == Some(unit.unit_id.as_str()) {
            fraction
        } else {
            0
        };
        let take =
            part + (remaining / WHOLE).min((unit.capacity_microunits - part) / WHOLE) * WHOLE;
        if take > 0 || amount == 0 {
            allocations.push(Allocation {
                unit_id: unit.unit_id.clone(),
                amount_microunits: take,
                memory_bytes: memory,
            });
            remaining -= take;
            if remaining == 0 {
                return Some(allocations);
            }
        }
    }
    None
}

fn matches_selector(unit: &Unit, selector: &Value) -> bool {
    for (key, allowed) in selector.as_object().into_iter().flatten() {
        let Some((kind, attribute)) = key.split_once('.') else {
            return false;
        };
        if kind != unit.kind {
            continue;
        }
        let Some(value) = unit.attributes.get(attribute) else {
            return false;
        };
        if !allowed
            .as_array()
            .into_iter()
            .flatten()
            .any(|item| item == value)
        {
            return false;
        }
    }
    true
}

pub(super) fn bytes(size: Option<&Value>) -> Option<i64> {
    let Some(size) = size else { return Some(0) };
    let text = size.as_str()?;
    let (count, suffix) = text.split_at_checked(text.len().checked_sub(2)?)?;
    let factor = match suffix {
        "Ki" => 1 << 10,
        "Mi" => 1 << 20,
        "Gi" => 1 << 30,
        _ => return None,
    };
    let Ok(count) = count.parse::<i64>() else {
        return None;
    };
    count.checked_mul(factor)
}

pub(super) fn micros(amount: &Value) -> Option<i64> {
    let number = amount.as_number()?.to_string();
    let (digits, power) = match number.split_once('e') {
        Some((digits, exponent)) => {
            let Ok(power) = exponent.parse::<i32>() else {
                return None;
            };
            (digits, power)
        }
        None => (number.as_str(), 0),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let Ok(length) = i32::try_from(fraction.len()) else {
        return None;
    };
    let Ok(places) = u32::try_from(6 + power - length) else {
        return None;
    };
    let Ok(value) = format!("{whole}{fraction}").parse::<i64>() else {
        return None;
    };
    value
        .checked_mul(10_i64.checked_pow(places)?)
        .filter(|n| *n > 0)
}
