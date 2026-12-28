//! Age persisted liveness, not the scheduler clock, to exercise real monitoring transactions.

use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{hold_lease, published_snapshot};
use crate::runs::helpers::TARGET;
use crate::runs::takeover_helpers::start_run;
use crate::runs::test_types::FakeHost;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store};
use crate::store_test_types::Backend;
use chrono::{TimeDelta, Utc};
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::runs::main::execution::monitor_runs::monitor_runs;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use dagnet_store::store::testing::{STATEMENTS, TRANSACTIONS};
use std::cell::{Cell, RefCell};
use uuid::Uuid;

/// Run number `id`'s task process last reported in `seconds` ago.
pub(crate) async fn age_heartbeat(store: &ControlStore, id: u128, seconds: i64) {
    let at = Utc::now() - TimeDelta::seconds(seconds);
    write(store, move |transaction| async move {
        query(
            transaction,
            "UPDATE {prefix}runs SET last_heartbeat_at=$1 WHERE run_id=$2",
            vec![Parameter::Time(at), Parameter::Id(Uuid::from_u128(id))],
        )
        .await
    })
    .await
    .expect("age the heartbeat");
}

/// The scheduler lease ran out long ago.
pub(crate) async fn expire_lease(store: &ControlStore) {
    let at = Utc::now() - TimeDelta::days(365);
    write(store, move |transaction| async move {
        query(
            transaction,
            "UPDATE {prefix}scheduler_lease SET expires_at=$1",
            vec![Parameter::Time(at)],
        )
        .await
    })
    .await
    .expect("expire the lease");
}

/// Every event in the run log, oldest first, by type and run.
pub(crate) async fn logged_events(store: &ControlStore) -> Vec<(String, String)> {
    write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT event_type, run_id FROM {prefix}lifecycle_event_log ORDER BY storage_id",
            Vec::new(),
        )
        .await
    })
    .await
    .expect("read the run log")
    .iter()
    .map(|row| {
        (
            row["event_type"].as_str().expect("event type").to_owned(),
            row["run_id"].as_str().unwrap_or_default().to_owned(),
        )
    })
    .collect()
}

/// How many of the log's events have type `event_type`.
pub(crate) fn count_of(events: &[(String, String)], event_type: &str) -> usize {
    events.iter().filter(|(kind, _)| kind == event_type).count()
}

/// A fresh `backend` store whose scheduler lease holds through the test, with `stale` started runs, numbered from 1, each writing its own node and silent for 50 seconds; and the lease's holder.
pub(crate) async fn silent_runs(
    store: &ControlStore,
    stale: usize,
) -> (dagnet_control::scheduler::models::SchedulerLease, Uuid) {
    migrate_store(store).await.expect("migrate");
    let location = create_location(store, "orders", "tester")
        .await
        .expect("location");
    let scope = (
        location,
        published_snapshot(store, (location, TARGET)).await,
    );
    let holder = Uuid::now_v7();
    let elected = acquire_lease(store, (holder, None))
        .await
        .expect("elect")
        .expect("leader");
    let lease = hold_lease(store, elected).await;
    for index in 1..=stale as u128 {
        let node = format!("orders_{index}");
        start_run(store, &lease, (scope, index, &[node.as_str()])).await;
        age_heartbeat(store, index, 50).await;
    }
    (lease, holder)
}

/// On a fresh `backend` store, `stale` running task processes fall silent and one monitor pass observes them: how many it marked, and the statements each of its writer turns issued; none when the backend isn't available.
pub(crate) async fn monitor_turn_cost(backend: Backend, stale: usize) -> Option<(usize, usize)> {
    let fixture = open_test_store(backend).await?;
    let store = &fixture.store;
    let (lease, _) = silent_runs(store, stale).await;
    let ((marked, turns), statements) = STATEMENTS
        .scope(Cell::new(0), async {
            let observed = TRANSACTIONS
                .scope(RefCell::new(Vec::new()), async {
                    let marked = monitor_runs::<FakeHost>(store, &lease).await;
                    (marked, TRANSACTIONS.with(RefCell::take))
                })
                .await;
            (observed, STATEMENTS.with(Cell::get))
        })
        .await;
    let writes = turns
        .iter()
        .filter(|mode| matches!(mode, TransactionMode::Write))
        .count();
    close_test_store(fixture).await;
    Some((marked.expect("monitor pass"), statements / writes))
}

/// The statuses of runs 1 to 5 at `location`, in run order.
pub(crate) async fn statuses(
    store: &ControlStore,
    location: Uuid,
) -> [dagnet_server::groups::models::RunStatus; 5] {
    let listed: std::collections::BTreeMap<Uuid, dagnet_server::groups::models::RunStatus> =
        crate::runs::claims_helpers::listed_runs(
            store,
            location,
            dagnet_server::runs::types::RunsListing::Newest(100, None),
        )
        .await
        .0
        .into_iter()
        .map(|record| (record.run_id, record.status))
        .collect();
    std::array::from_fn(|index| listed[&Uuid::from_u128(index as u128 + 1)])
}
