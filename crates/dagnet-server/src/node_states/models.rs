//! Node states' versioned in-memory views and the state record pages read.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api::models::{CachedJson, NodeStatusUpdate};
use crate::node_states::types::{NodeStateHost, TargetCaches};
use dagnet_store::store::models::ControlStore;

/// Every current node's state at one version, with what the host shows beside them; `snapshot_id` is null before the first publication.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct NodeStatesRecord<S, E> {
    pub snapshot_id: Option<Uuid>,
    pub version: u64,
    pub states: BTreeMap<String, S>,
    #[serde(flatten)]
    pub extra: E,
}

/// What a host that shows nothing beside its node states adds to them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct NoExtra {}

/// This server's views, keyed by location and target; clones share them.
#[derive(Debug)]
pub struct NodeStateCache<H: NodeStateHost> {
    pub(crate) store: ControlStore,
    pub(crate) targets: TargetCaches<H>,
    pub(crate) updates: tokio::sync::broadcast::Sender<NodeStatusUpdate>,
}

impl<H: NodeStateHost> Clone for NodeStateCache<H> {
    fn clone(&self) -> Self {
        Self {
            store: self.store.clone(),
            targets: self.targets.clone(),
            updates: self.updates.clone(),
        }
    }
}

/// One target's current view; `refresh` serializes the store reads that replace it.
#[derive(Debug)]
pub(crate) struct TargetCache<H: NodeStateHost> {
    pub(crate) target_hash: String,
    pub(crate) view: RwLock<Option<Arc<TargetView<H>>>>,
    pub(crate) refresh: tokio::sync::Mutex<()>,
    pub(crate) dirty: AtomicBool,
    pub(crate) scheduled: AtomicBool,
    /// A store signal named this target since its last refresh, so the refresh pushes a notice even when nothing changed.
    pub(crate) announce: AtomicBool,
    /// Open change streams and pending view reads; signals refresh held targets and drop idle ones.
    pub(crate) watchers: AtomicUsize,
    /// The serialized check list, dropped by every signal that names the target.
    pub(crate) checks: Mutex<HeldChecks>,
    pub(crate) runs: Mutex<std::collections::VecDeque<HeldRunDelta>>,
}

/// Shared only within one target. Subscribe before reading to catch concurrent writes.
#[derive(Debug)]
pub(crate) struct HeldRunDelta {
    pub(crate) id: Uuid,
    pub(crate) view: crate::runs::models::RunView,
    pub(crate) changes: tokio::sync::broadcast::Receiver<crate::changes::types::ChangeMessage>,
    pub(crate) value: Arc<tokio::sync::OnceCell<serde_json::Value>>,
}

impl<H: NodeStateHost> TargetCache<H> {
    pub(crate) fn new(target_hash: String) -> Self {
        Self {
            target_hash,
            view: RwLock::default(),
            refresh: tokio::sync::Mutex::default(),
            dirty: AtomicBool::default(),
            scheduled: AtomicBool::default(),
            announce: AtomicBool::default(),
            watchers: AtomicUsize::default(),
            checks: Mutex::default(),
            runs: Mutex::default(),
        }
    }
}

/// A target's check list and the signal generation it was read at; a signal bumps the generation and drops the list.
#[derive(Debug, Default)]
pub(crate) struct HeldChecks {
    pub(crate) generation: u64,
    pub(crate) list: Option<HeldCheckList>,
}

/// A serialized check list, tagged by its snapshot and content, and the snapshot it was read under.
#[derive(Clone, Debug)]
pub struct HeldCheckList {
    pub(crate) snapshot_id: Option<Uuid>,
    pub json: CachedJson,
    pub failing_checks: Option<u64>,
}

/// A change stream or pending read holds the target until this guard drops.
#[derive(Debug)]
pub struct NodeStatesWatch<H: NodeStateHost> {
    pub(crate) entry: Arc<TargetCache<H>>,
}

impl<H: NodeStateHost> Drop for NodeStatesWatch<H> {
    fn drop(&mut self) {
        self.entry.watchers.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The host's in-memory position and changed check rows. Absent rows request a fresh listing; an empty array means no change.
#[derive(Debug, Default)]
pub struct CheckDelta {
    pub cursor: Option<serde_json::Value>,
    pub rows: Option<Vec<serde_json::Value>>,
}

/// One version of a target's states; its states body is serialized at most once.
#[derive(Debug)]
pub struct TargetView<H: NodeStateHost> {
    pub version: u64,
    pub(crate) check_cursor: Option<serde_json::Value>,
    pub catalog: Arc<SnapshotCatalog<H>>,
    pub states: Arc<BTreeMap<String, H::State>>,
    pub extra: Arc<H::Extra>,
    pub(crate) states_body: tokio::sync::OnceCell<Bytes>,
}

/// A snapshot's node records without their states, and what the host keeps to read the states from.
#[derive(Debug)]
pub struct SnapshotCatalog<H: NodeStateHost> {
    pub snapshot_id: Option<Uuid>,
    pub records: Vec<H::Record>,
    pub inputs: H::Inputs,
    /// The serialized records, which every state version of the snapshot lists.
    pub(crate) body: tokio::sync::OnceCell<Bytes>,
}

impl<H: NodeStateHost> SnapshotCatalog<H> {
    /// The catalog of `snapshot_id`, or of no publication yet when it is `None`.
    #[must_use]
    pub fn new(snapshot_id: Option<Uuid>, records: Vec<H::Record>, inputs: H::Inputs) -> Self {
        #[cfg(any(test, feature = "test-support"))]
        crate::node_states::testing::count_body(crate::node_states::testing::CATALOG);
        Self {
            snapshot_id,
            records,
            inputs,
            body: tokio::sync::OnceCell::new(),
        }
    }
}
