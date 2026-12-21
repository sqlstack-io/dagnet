//! Device capacities and allocations use the same fixed point representation.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ResourceUnit {
    pub unit_id: String,
    pub kind: String,
    pub capacity_micros: u64,
    pub divisible: bool,
    pub memory_bytes: u64,
    pub live_free_bytes: Option<u64>,
    pub max_shares: Option<u32>,
    pub attributes: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Demand {
    pub amount_micros: u64,
    pub memory_bytes: u64,
    pub attributes: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Grant {
    pub unit_id: String,
    pub amount_micros: u64,
    pub memory_bytes: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TaskRequest {
    pub node: String,
    pub resources: BTreeMap<String, Demand>,
}

impl TaskRequest {
    pub fn fits(&self, units: &[ResourceUnit]) -> bool {
        crate::resources::_helpers::placement::place(units, &[], self, true).is_some()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Enforcement {
    Hard,
    Watchdog,
    Admission,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Heartbeat {
    pub worker_id: Uuid,
    pub pool: String,
    pub units: Vec<ResourceUnit>,
    pub enforcement: Enforcement,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct QueuedTask {
    pub task_id: Uuid,
    pub pool: String,
    pub placement_timeout_ms: u32,
    pub request: TaskRequest,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ClaimedTask {
    pub task_id: Uuid,
    pub lease_id: Uuid,
    pub worker_id: Uuid,
    pub node: String,
    pub grants: Vec<Grant>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskOutcome {
    Succeeded,
    Failed,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Completion {
    pub claim: ClaimedTask,
    pub outcome: TaskOutcome,
}
