//! What a host supplies to the node states cache: its node records, their states and what it shows beside them.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use uuid::Uuid;

use crate::node_states::models::{SnapshotCatalog, TargetCache, TargetView};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// A target's read: its catalog, every node's state, and what the host shows beside them.
pub type TargetRead<H> = (
    Arc<SnapshotCatalog<H>>,
    BTreeMap<String, <H as NodeStateHost>::State>,
    <H as NodeStateHost>::Extra,
);

/// One held target: its location and target, and its cache entry.
pub(crate) type HeldTarget<H> = ((Uuid, String), Arc<TargetCache<H>>);

/// Each held target's view, keyed by location and target.
pub(crate) type TargetCaches<H> = Arc<Mutex<HashMap<(Uuid, String), Arc<TargetCache<H>>>>>;

/// The host reads a target's current nodes and their states; the cache holds, diffs and pushes them.
pub trait NodeStateHost: Sized + Send + Sync + 'static {
    /// A current node as the node list shows it, without its state.
    type Record: Serialize + std::fmt::Debug + Send + Sync + 'static;
    /// A node's state.
    type State: Serialize + Clone + PartialEq + std::fmt::Debug + Send + Sync + 'static;
    /// What the host shows beside the states, flattened into the states record; a change to it is pushed as `full`.
    type Extra: Serialize + Clone + PartialEq + std::fmt::Debug + Send + Sync + 'static;
    /// What the host keeps of a snapshot besides its records, to read states from.
    type Inputs: Default + std::fmt::Debug + Send + Sync + 'static;
    /// The current catalog, reusing `previous`'s while the snapshot is unchanged, every node's state and the extra.
    fn read_target(
        store: &ControlStore,
        scope: (Uuid, &str),
        previous: Option<Arc<TargetView<Self>>>,
    ) -> impl Future<Output = Result<TargetRead<Self>, ControlError>> + Send;
}
