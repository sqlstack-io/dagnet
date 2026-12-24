use crate::runs::helpers::{TARGET, queued_run, stored_run};
use crate::runs::test_types::RunCoreTestCase;
use crate::runs::test_types::{FakeChange, FakeChangeRequest, FakeHost};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::runs::main::execution::change_run_batch::change_run_batch;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::models::{RunAuthority, RunOutcome};
use dagnet_server::runs::types::WorkerClaim;
use std::collections::BTreeMap;
use uuid::Uuid;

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
                        exit_code: None,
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
