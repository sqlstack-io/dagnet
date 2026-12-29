use std::collections::BTreeMap;

use crate::inventory::_helpers::placement::fits;
use crate::inventory::models::{Reading, Unit};
use serde_json::Value;
use uuid::Uuid;

/// A node must fit on one host. A busy host is still capable of running it later.
pub fn unplaceable(requests: &BTreeMap<String, Value>, readings: &[Reading]) -> Vec<String> {
    let mut hosts: BTreeMap<Uuid, Vec<&Unit>> = BTreeMap::new();
    for reading in readings {
        hosts
            .entry(reading.host_id)
            .or_default()
            .push(&reading.unit);
    }
    let mut missing: Vec<String> = Vec::new();
    for (key, request) in requests {
        if !hosts.values().any(|units| fits(request, units)) {
            missing.push(key.clone());
        }
    }
    missing
}
