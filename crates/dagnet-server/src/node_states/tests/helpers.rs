//! A host whose node states a test sets directly, by location, so the cache's own behaviour is what a test sees.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use uuid::Uuid;

use crate::node_states::_helpers::bodies::{nodes_json, states_json};
use crate::node_states::_helpers::views::{current_view, refresh_view, target_cache};
use crate::node_states::main::start_node_states::start_node_states;
use crate::node_states::models::{CheckDelta, NoExtra, SnapshotCatalog, TargetView};
use crate::node_states::testing::take_bodies;
use crate::node_states::tests::test_types::SetStates;
use crate::node_states::types::{NodeStateHost, TargetRead};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::open_store_with::open_store_with;
use dagnet_store::store::models::{ControlStore, ResolvedChanges, StoreHost};

/// Each test location's node states, as the next read returns them.
static STATES: LazyLock<Mutex<HashMap<Uuid, BTreeMap<String, u32>>>> =
    LazyLock::new(Mutex::default);

/// Each test location's published snapshot, when a test publishes one; the nil snapshot otherwise.
static SNAPSHOTS: LazyLock<Mutex<HashMap<Uuid, Uuid>>> = LazyLock::new(Mutex::default);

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
        let snapshot_id = SNAPSHOTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&location_id)
            .copied()
            .unwrap_or_default();
        let catalog = previous
            .map(|view| view.catalog.clone())
            .filter(|catalog| catalog.snapshot_id == Some(snapshot_id))
            .unwrap_or_else(|| {
                Arc::new(SnapshotCatalog::new(
                    Some(snapshot_id),
                    states.keys().cloned().collect(),
                    (),
                ))
            });
        Ok((catalog, states, NoExtra {}))
    }

    async fn changed_checks(
        _: &ControlStore,
        (_, target): (Uuid, &str),
        previous: Option<&serde_json::Value>,
        changed: Option<&BTreeMap<String, u32>>,
    ) -> Result<CheckDelta, ControlError> {
        if target != "checks" {
            return Ok(CheckDelta::default());
        }
        let event = previous
            .and_then(serde_json::Value::as_u64)
            .unwrap_or_default()
            + 1;
        Ok(CheckDelta {
            cursor: Some(event.into()),
            rows: changed.map(|_| vec![serde_json::json!({"event_id": event})]),
        })
    }
}

/// Set the states the location's next read returns.
pub(crate) fn set_states(location_id: Uuid, states: BTreeMap<String, u32>) {
    STATES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(location_id, states);
}

/// Publish `snapshot_id` for the location, so its next read builds a new catalog.
pub(crate) fn set_snapshot(location_id: Uuid, snapshot_id: Uuid) {
    SNAPSHOTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(location_id, snapshot_id);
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

/// Set in the child process that runs the readers, so no other test's cache adds to the process-wide counts.
const CHILD_READERS_VARIABLE: &str = "DAGNET_TEST_BODY_READERS";
/// Marks the counts the child prints.
const BUILT: &str = "built bodies: ";

/// Run the current test again in its own process, where `readers` read the first view's node list and states at once and then the next version's, and return the bodies each round built; `None` in that process, after it prints them.
pub(crate) fn built_bodies_in_own_process(readers: usize) -> Option<([usize; 3], [usize; 3])> {
    let Ok(child_readers) = std::env::var(CHILD_READERS_VARIABLE) else {
        return Some(bodies_built_by_child(readers));
    };
    let built = runtime().block_on(read_concurrently(
        child_readers.parse().expect("reader count"),
    ));
    println!("{BUILT}{}", serde_json::to_string(&built).expect("JSON"));
    None
}

fn bodies_built_by_child(readers: usize) -> ([usize; 3], [usize; 3]) {
    let thread = std::thread::current();
    let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            thread.name().expect("test thread name"),
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_READERS_VARIABLE, readers.to_string())
        .output()
        .expect("run readers");
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .find_map(|line| line.split_once(BUILT))
        .map(|(_, counts)| serde_json::from_str(counts).expect("counts"))
        .unwrap_or_else(|| panic!("no counts in {stdout}"))
}

async fn read_concurrently(readers: usize) -> ([usize; 3], [usize; 3]) {
    let directory = tempfile::tempdir().expect("directory");
    let store = unread_store(&directory).await;
    let location = Uuid::now_v7();
    set_states(location, states(20, 1));
    let (cache, _) = start_node_states::<SetStates>(&store, &tokio::sync::broadcast::channel(1).0);
    let _ = take_bodies();
    let (first, _) = current_view(&cache, (location, "development"), None)
        .await
        .expect("first view");
    read_all(&first, readers).await;
    let first_built = take_bodies();
    set_states(location, states(20, 2));
    let entry = target_cache(&cache, (location, "development"));
    let next = refresh_view(&cache, (location, "development"), (&entry, true))
        .await
        .expect("refresh");
    assert_eq!(
        next.version,
        first.version + 1,
        "the refresh made a version"
    );
    read_all(&next, readers).await;
    (first_built, take_bodies())
}

async fn read_all(view: &Arc<TargetView<SetStates>>, readers: usize) {
    let reads = (0..readers).map(|_| {
        let view = view.clone();
        tokio::spawn(async move {
            nodes_json(&view).await.expect("node list");
            states_json(&view).await.expect("states");
        })
    });
    for read in futures_util::future::join_all(reads).await {
        read.expect("reader");
    }
}
