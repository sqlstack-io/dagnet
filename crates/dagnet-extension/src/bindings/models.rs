use chrono::{DateTime, Utc};
use dagnet_server::groups::models::RunStatus;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;
/// Local credential commands cannot return a warehouse work record.
#[derive(Debug, Serialize)]
pub(crate) enum NoWorkRecord {}
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Run {
    pub(crate) run_id: Uuid,
    pub(crate) kind: String,
    pub(crate) status: RunStatus,
    pub(crate) job_key: Option<String>,
    pub(crate) queued_at: DateTime<Utc>,
    pub(crate) started_at: Option<DateTime<Utc>>,
    pub(crate) ended_at: Option<DateTime<Utc>>,
    pub(crate) status_reason: Option<String>,
    pub(crate) last_event_storage_id: i64,
    #[serde(flatten)]
    pub(crate) fields: Map<String, Value>,
}

/// What the standalone server reports about itself; it prunes only finished runs' output.
#[derive(Clone, Debug)]
pub(crate) struct StandaloneFacts {
    pub(crate) scheduler: bool,
    pub(crate) run_output_days: i64,
    pub(crate) control_retention: dagnet_server::platform::models::ControlRetention,
}

/// A change stream's hold on its target's asset node states, which keeps them refreshed while it is open.
#[derive(Debug)]
pub(crate) struct StandaloneWatch {
    pub(crate) _watch: dagnet_server::node_states::models::NodeStatesWatch<
        dagnet_server::scheduler::models::AssetRunHost,
    >,
}
