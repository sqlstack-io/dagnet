use crate::location_helpers::create_location;
use crate::runs::test_types::RunCoreTestCase;
use crate::runs::test_types::{FakeChange, FakeChangeRequest, FakeHost, FakeRequest};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::runs::main::execution::change_run_batch::change_run_batch;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::models::{RunAuthority, RunOutcome};
use dagnet_server::runs::types::WorkerClaim;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

const TARGET: &str = "local";

/// A published snapshot at a new location, and one queued plain run of it.
async fn queued_run(store: &ControlStore) -> (Uuid, Uuid) {
    let location_id = create_location(store, "orders", "tester")
        .await
        .expect("location");
    let snapshot_id = Uuid::now_v7();
    let request = FakeRequest {
        run_id: Uuid::now_v7(),
        snapshot_id,
        location_id,
        target: TARGET.into(),
        selection: BTreeSet::from(["orders".to_owned()]),
        requested_by: "tester".into(),
        pools: BTreeMap::new(),
        retry: None,
        stale_reads: Vec::new(),
    };
    let run_id = request.run_id;
    let stored = serde_json::to_value(&request).expect("request");
    write(store, move |transaction| async move {
        let now = transaction.now;
        let (transaction, _) = query(
            transaction,
            "INSERT INTO {prefix}snapshots (snapshot_id, location_id, target, generation, git_dirty, \
             environment_hash, {prefix}version, manifest_digest, published_at) \
             VALUES ($1, $2, $3, 1, $4, 'e', '0', 'm', $5)",
            vec![
                Parameter::Id(snapshot_id),
                Parameter::Id(location_id),
                Parameter::Text(TARGET.into()),
                Parameter::Boolean(false),
                Parameter::Time(now),
            ],
        )
        .await?;
        let (transaction, _) = query(
            transaction,
            "INSERT INTO {prefix}current_snapshots (location_id, target, snapshot_id) VALUES ($1, $2, $3)",
            vec![
                Parameter::Id(location_id),
                Parameter::Text(TARGET.into()),
                Parameter::Id(snapshot_id),
            ],
        )
        .await?;
        query(
            transaction,
            "INSERT INTO {prefix}runs (run_id, location_id, target, snapshot_id, kind, origin, root_run_id, \
             requested_by, selection_json, request_json, write_set_digest, status, queued_at, \
             node_counts_json, last_event_storage_id) \
             VALUES ($1, $2, $3, $4, 'adhoc', 'manual', $1, 'tester', $5, $6, 'w', 'queued', $7, $8, 0)",
            vec![
                Parameter::Id(run_id),
                Parameter::Id(location_id),
                Parameter::Text(TARGET.into()),
                Parameter::Id(snapshot_id),
                Parameter::Json(serde_json::json!(["orders"])),
                Parameter::Json(stored),
                Parameter::Time(now),
                Parameter::Json(serde_json::json!({})),
            ],
        )
        .await
    })
    .await
    .expect("seed the queued run");
    (location_id, run_id)
}

async fn stored_run(store: &ControlStore, run_id: Uuid) -> serde_json::Value {
    write(store, move |transaction| async move {
        query(
            transaction,
            "SELECT status, worker_instance, ended_at FROM {prefix}runs WHERE run_id=$1",
            vec![Parameter::Id(run_id)],
        )
        .await
    })
    .await
    .expect("read the run")
    .into_iter()
    .next()
    .map(|row| serde_json::to_value(row).expect("row"))
    .expect("the run")
}

#[test]
fn given_a_queued_run_of_a_minimal_host_when_its_worker_reports_then_the_run_core_claims_it_once_and_ends_it()
 {
    let test_cases = [
        RunCoreTestCase {
            description: "a run that succeeds",
            outcome: RunOutcome::Success,
            expected_status: "success",
        },
        RunCoreTestCase {
            description: "a run that fails",
            outcome: RunOutcome::Failed,
            expected_status: "failed",
        },
    ];
    for backend in [Backend::Sqlite, Backend::Postgres] {
        for test_case in &test_cases {
            run(async {
                let Some(test_store) = open_test_store(backend).await else {
                    return;
                };
                let store = &test_store.store;
                migrate_store(store).await.expect("migrate");
                let (location_id, run_id) = queued_run(store).await;
                let lease = acquire_lease(store, (Uuid::now_v7(), None))
                    .await
                    .expect("lease")
                    .expect("free lease");
                let claim = claim_next_run::<FakeHost>(
                    store,
                    &lease,
                    &BTreeMap::new(),
                    (location_id, TARGET),
                )
                .await
                .expect("claim")
                .expect("the queued run");
                assert_eq!(claim.request.run_id, run_id, "{}", test_case.description);
                assert!(
                    !stored_run(store, run_id).await["worker_instance"].is_null(),
                    "{}: the claim names its worker",
                    test_case.description
                );
                assert!(
                    claim_next_run::<FakeHost>(
                        store,
                        &lease,
                        &BTreeMap::new(),
                        (location_id, TARGET)
                    )
                    .await
                    .expect("second claim")
                    .is_none(),
                    "{}: a claimed run is not claimed again",
                    test_case.description
                );
                let changes = [
                    FakeChange::Started,
                    FakeChange::Finished {
                        outcome: test_case.outcome,
                        reason: test_case.description.into(),
                        reason_code: None,
                    },
                ]
                .map(|change| FakeChangeRequest {
                    event_id: Uuid::now_v7(),
                    run_id,
                    claim_id: Some(claim.claim_id()),
                    change,
                });
                let applied = change_run_batch::<FakeHost>(
                    store,
                    (
                        RunAuthority::Worker {
                            run_id,
                            claim_id: claim.claim_id(),
                        },
                        &changes,
                    ),
                    None,
                )
                .await
                .expect("report");
                assert_eq!(applied, [true, true], "{}", test_case.description);
                let ended = stored_run(store, run_id).await;
                assert_eq!(
                    ended["status"], test_case.expected_status,
                    "{}",
                    test_case.description
                );
                assert!(
                    !ended["ended_at"].is_null(),
                    "{}: an ended run records when",
                    test_case.description
                );
                close_test_store(test_store).await;
            });
        }
    }
}
