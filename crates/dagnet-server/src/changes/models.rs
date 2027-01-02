//! Changes: what a transaction changed, and the topics its subscribers hear about.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use dagnet_store::store::models::ChangeKey;

/// One server's bounded set of reads, before applying any person's permissions.
#[derive(Debug)]
pub struct TargetReads<K, V> {
    pub(crate) entries: std::sync::Mutex<std::collections::VecDeque<HeldRead<K, V>>>,
    pub(crate) shared_writers: bool,
    pub(crate) topics: &'static [ChangeTopic],
}

impl<K, V> TargetReads<K, V> {
    /// An empty slice invalidates on every topic for the target.
    pub fn new(topics: &'static [ChangeTopic]) -> Self {
        Self {
            entries: Default::default(),
            topics,
            shared_writers: false,
        }
    }

    /// Claims on a target can change when a different location starts writing it.
    pub(crate) fn with_shared_writers() -> Self {
        Self {
            shared_writers: true,
            ..Self::new(&[])
        }
    }
}

#[derive(Debug)]
pub(crate) struct HeldRead<K, V> {
    pub(crate) location_id: Uuid,
    pub(crate) target: String,
    pub(crate) query: K,
    pub(crate) changes: tokio::sync::broadcast::Receiver<crate::changes::types::ChangeMessage>,
    pub(crate) value: crate::changes::types::ReadSlot<V>,
}

/// Transaction-local invalidations, not another durable lifecycle or event log.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    /// The run itself changed: queued, claimed, started, ended, cancelled, retried or acknowledged.
    Run(Uuid),
    /// Work inside the run moved on, such as a node finishing; run listings never hear of it.
    RunProgress(Uuid),
    Trigger(Uuid),
    Snapshot(Uuid, String),
    NodeStatus(Uuid, String),
    /// A condition was acknowledged or withdrawn, or retention removed runs. The runs topic reloads without a live run ID.
    Attention(Uuid, String),
    /// A location target checked in or reported health other than a warehouse sync, such as a load or connection check.
    LocationHealth(Uuid, String),
    /// A location target reported how its warehouse sync is going.
    WarehouseSync(Uuid, String),
    /// Work was queued for a location target, such as a person's plan.
    LocationWork(Uuid, String),
    Credentials,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChangeTopic {
    Runs,
    Run(Uuid),
    Ticks,
    Snapshot,
    NodeStatus,
    /// Only people's feeds carry it, so the pages they watch reload; a location knows its own health.
    LocationHealth,
    /// Only people's feeds carry it, like `LocationHealth`.
    WarehouseSync,
    /// Only locations' feeds carry it, so a location claims new work without waiting for its next poll.
    LocationWork,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChangedScope {
    pub(crate) location_id: Uuid,
    pub(crate) target: String,
}

impl From<Change> for ChangeKey {
    fn from(change: Change) -> Self {
        Self(serde_json::to_string(&change).unwrap_or_default())
    }
}
