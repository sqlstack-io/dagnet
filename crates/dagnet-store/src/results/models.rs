//! Immutable result evidence. The caller supplies scope from the authorized run.
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use uuid::Uuid;

/// The server binds the worker's authenticated session to one expanded node in the pinned run.
#[derive(Clone, Debug)]
pub struct ItemClaim {
    pub run_id: Uuid,
    pub node_key: String,
    pub claim_id: Uuid,
    pub worker_session_id: Uuid,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResultReceipt {
    pub execution_id: Uuid,
    pub run_id: Uuid,
    pub location_id: Option<Uuid>,
    pub snapshot_id: Option<Uuid>,
    pub target: String,
    pub store_hash: String,
    pub snapshot_name: String,
    pub node_type: String,
    pub node_name: String,
    pub partition_key: String,
    pub item_key: Option<String>,
    pub requested_version: String,
    pub materialized: bool,
    pub committed_at: DateTime<Utc>,
    pub digest: String,
    pub cache_key: Option<String>,
    pub reason: String,
    pub outcome: ResultOrigin,
    pub inputs: BTreeMap<String, InputRead>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum ResultOrigin {
    Built {
        definition_hash: String,
        version_hash: Option<String>,
        definition_json: Value,
        metadata_json: Value,
    },
    Reused {
        source_execution_id: Uuid,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputRead {
    pub input_kind: String,
    pub input_name: String,
    pub input_version: Option<String>,
    pub source_run_id: Option<Uuid>,
    pub read_mode: String,
    pub digest: Option<String>,
    pub evidence_json: Value,
}
