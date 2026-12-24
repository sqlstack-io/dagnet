//! A host whose node states a test sets directly, by location, so the cache's own behaviour is what a test sees.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use uuid::Uuid;

use crate::node_states::models::{NoExtra, SnapshotCatalog, TargetView};
use crate::node_states::tests::test_types::SetStates;
use crate::node_states::types::{NodeStateHost, TargetRead};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::open_store_with::open_store_with;
use dagnet_store::store::models::{ControlStore, ResolvedChanges, StoreHost};

/// Each test location's node states, as the next read returns them.
static STATES: LazyLock<Mutex<HashMap<Uuid, BTreeMap<String, u32>>>> =
    LazyLock::new(Mutex::default);

impl NodeStateHost for SetStates {
    type Record = String;
    type State = u32;
    type Extra = NoExtra;
    type Inputs = ();
    async fn read_target(
        _: &ControlStore,
        (location_id, _): (Uuid, &str),
        previous: Option<Arc<TargetView<Self>>>,
    ) -> Result<TargetRead<Self>, ControlError> {
        let states = STATES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&location_id)
            .cloned()
            .unwrap_or_default();
        let catalog = match previous {
            Some(view) => view.catalog.clone(),
            None => Arc::new(SnapshotCatalog::new(
                Some(Uuid::nil()),
                states.keys().cloned().collect(),
                (),
            )),
        };
        Ok((catalog, states, NoExtra {}))
    }
}

/// Set the states the location's next read returns.
pub(crate) fn set_states(location_id: Uuid, states: BTreeMap<String, u32>) {
    STATES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(location_id, states);
}

/// A store the host never reads; the cache only keeps it.
pub(crate) async fn unread_store(directory: &tempfile::TempDir) -> ControlStore {
    let path = directory.path().join("control.sqlite3");
    open_store_with(
        path.to_str().expect("path"),
        StoreHost {
            prefix: "dgn_",
            writer_lock: (i32::from_be_bytes(*b"dgn_"), 1),
            resolve: |transaction, _| {
                Box::pin(async move { Ok((transaction, ResolvedChanges::default())) })
            },
            log_long_hold: |_, _, _| {},
            stop_over_budget: |_| true,
            log_line: |_| {},
        },
    )
    .await
    .expect("store")
}

/// `count` nodes, each at `value`.
pub(crate) fn states(count: usize, value: u32) -> BTreeMap<String, u32> {
    (0..count)
        .map(|index| (format!("asset:orders_{index:04}"), value))
        .collect()
}

/// A runtime of its own for each case, so the cache's refresh task runs beside the test.
pub(crate) fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime")
}
