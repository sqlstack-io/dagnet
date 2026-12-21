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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invocation: Option<serde_json::Value>,
    pub resources: BTreeMap<String, Demand>,
}

impl TaskRequest {
    pub fn fits(&self, units: &[ResourceUnit]) -> bool {
        crate::resources::_helpers::placement::place(units, &[], self, true).is_some()
    }

    pub fn matches_grants(&self, units: &[ResourceUnit], grants: &[Grant]) -> bool {
        let Some(mut expected) =
            crate::resources::_helpers::placement::place(units, &[], self, true)
        else {
            return false;
        };
        let mut actual = grants.to_vec();
        expected.sort_by(|a, b| a.unit_id.cmp(&b.unit_id));
        actual.sort_by(|a, b| a.unit_id.cmp(&b.unit_id));
        expected == actual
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
#[serde(rename_all = "snake_case")]
pub enum Environment {
    Uv,
    Image { code_hash: String, env_hash: String },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Heartbeat {
    pub worker_id: Uuid,
    pub pool: String,
    pub units: Vec<ResourceUnit>,
    pub enforcement: Enforcement,
    pub environment: Option<Environment>,
}

impl Heartbeat {
    pub fn supports(&self, request: &TaskRequest) -> bool {
        let Some(invocation) = &request.invocation else {
            return true;
        };
        let bundle = &invocation["bundle"];
        let (Some(code), Some(env)) = (bundle["code_hash"].as_str(), bundle["env_hash"].as_str())
        else {
            return false;
        };
        match &self.environment {
            Some(Environment::Uv) => true,
            Some(Environment::Image {
                code_hash,
                env_hash,
            }) => code_hash == code && env_hash == env,
            None => false,
        }
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invocation: Option<serde_json::Value>,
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
