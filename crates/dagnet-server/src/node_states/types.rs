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

    /// Return whole-target listing rows once per refresh even when aggregates compare equal; establish a cursor without rows when `changed` is absent.
    fn changed_checks(
        _store: &ControlStore,
        _scope: (Uuid, &str),
        _previous_cursor: Option<&serde_json::Value>,
        _changed: Option<&BTreeMap<String, Self::State>>,
    ) -> impl Future<Output = Result<crate::node_states::models::CheckDelta, ControlError>> + Send
    {
        std::future::ready(Ok(crate::node_states::models::CheckDelta::default()))
    }
}

/// The host reads its checks' results and the rows a result kept; the cache holds the list of newest results.
pub trait CheckHost: NodeStateHost {
    /// One result of one check.
    type CheckResult: Serialize + Send + 'static;
    /// The rows a result kept.
    type Evidence: Serialize + Send + 'static;
    /// Hosts with a sidebar count classify their own outcomes before serialization.
    fn failing_check_count(_checks: &[Self::CheckResult]) -> Option<u64> {
        None
    }
    /// The newest result of every check of the target.
    fn latest_checks(
        transaction: dagnet_store::store::models::ControlTransaction,
        scope: (Uuid, &str),
    ) -> impl Future<
        Output = Result<
            (
                dagnet_store::store::models::ControlTransaction,
                Vec<Self::CheckResult>,
            ),
            ControlError,
        >,
    > + Send;
    /// Check `binding_key`'s newest `limit` results, newest first; none for an unknown check.
    fn check_history(
        transaction: dagnet_store::store::models::ControlTransaction,
        check: (Uuid, &str, &str),
        limit: u32,
    ) -> impl Future<
        Output = Result<
            (
                dagnet_store::store::models::ControlTransaction,
                Vec<Self::CheckResult>,
            ),
            ControlError,
        >,
    > + Send;
    /// One result's kept rows, read and audited with the host's evidence permission; `None` when it kept none.
    fn check_evidence(
        store: &ControlStore,
        credentials: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        check: (Uuid, &str, &str),
        event_id: Uuid,
    ) -> impl Future<Output = Result<Option<Self::Evidence>, ControlError>> + Send;
    /// The rows run `run` kept of its result `result_id`; `None` when the run is not here or the result is not its own.
    fn run_check_evidence(
        store: &ControlStore,
        credentials: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        result: ((Uuid, &str, Uuid), &str),
        default_role: crate::api::models::DefaultRole,
    ) -> impl Future<Output = Result<Option<Self::Evidence>, ControlError>> + Send;
}
