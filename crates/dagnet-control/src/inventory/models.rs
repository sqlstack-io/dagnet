use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// One physical unit. Capacity is fixed point; free memory is an observation, not a reservation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub unit_id: String,
    pub kind: String,
    pub capacity_microunits: i64,
    pub divisible: bool,
    pub memory_bytes: i64,
    pub live_free_bytes: Option<i64>,
    pub attributes: BTreeMap<String, String>,
}

/// One fresh reading from a host that can serve the requested target.
#[derive(Debug, Deserialize)]
pub struct Reading {
    pub host_id: Uuid,
    pub enforcement: String,
    pub last_seen_at: DateTime<Utc>,
    #[serde(flatten)]
    pub unit: Unit,
}

/// A single unit's contribution to an all-or-nothing placement.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Allocation<'a> {
    pub unit_id: &'a str,
    pub amount_microunits: i64,
    pub memory_bytes: i64,
}
