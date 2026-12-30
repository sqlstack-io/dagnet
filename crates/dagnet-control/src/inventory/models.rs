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
pub(crate) struct Allocation {
    pub unit_id: String,
    pub amount_microunits: i64,
    pub memory_bytes: i64,
}

/// One grant to a node attempt. The session, not the unit name, identifies its owner.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, utoipa::ToSchema)]
pub struct Lease {
    pub lease_id: Uuid,
    pub node_key: String,
    pub attempt: i64,
    pub unit_id: String,
    pub amount_microunits: i64,
    pub memory_bytes: i64,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug)]
pub struct NodeAttempt<'a> {
    pub run_id: Uuid,
    pub claim_id: Uuid,
    pub node_key: &'a str,
    pub attempt: i64,
    pub session_id: Uuid,
}

#[derive(Debug)]
pub enum Admission {
    Waiting(DateTime<Utc>),
    TimedOut,
    Unplaceable,
    Granted(Uuid, Vec<Lease>),
}

#[derive(Debug, Deserialize)]
pub(crate) struct Waiter {
    pub run_id: Uuid,
    pub sandbox_worker_session_id: Option<Uuid>,
    pub location_id: Uuid,
    pub target: String,
    pub node_key: String,
    pub requested_at: DateTime<Utc>,
    pub body: serde_json::Value,
}
