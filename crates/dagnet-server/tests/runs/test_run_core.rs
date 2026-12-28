use crate::runs::helpers::{TARGET, event_offsets, queued_run, stored_run};
use crate::runs::test_types::{FakeChange, FakeChangeRequest, FakeHost};
use crate::runs::test_types::{RunCoreTestCase, RunStampsTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use chrono::{DateTime, Utc};
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::runs::main::execution::change_run_batch::change_run_batch;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::models::{RunAuthority, RunOutcome};
use dagnet_server::runs::types::TaskProcessClaim;
use dagnet_store::store::testing::with_database_clock;
use std::collections::BTreeMap;
use uuid::Uuid;

/// A store clock on a whole millisecond, as SQLite's clock reads.
const STAMPS_CLOCK: &str = "2026-12-24T09:00:00.000Z";
/// The claim, then the start reported in one batch and the finish in the next, each after the last.
const STAMP_OFFSETS: &[i64] = &[0, 1, 2];

#[test]
fn given_a_queued_run_of_a_minimal_host_when_its_task_process_reports_then_the_run_core_claims_it_once_and_ends_it()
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
                    "{}: the claim names its task process",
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
                        RunAuthority::TaskProcess {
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

#[test]
fn given_a_run_reported_in_two_batches_when_the_store_clock_stands_still_then_each_event_is_stamped_after_the_last()
 {
    let test_cases = [
        RunStampsTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_offsets: STAMP_OFFSETS,
        },
        RunStampsTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_offsets: STAMP_OFFSETS,
        },
    ];
    let clock: DateTime<Utc> = DateTime::parse_from_rfc3339(STAMPS_CLOCK)
        .expect("clock")
        .to_utc();
    for test_case in test_cases {
        run(async {
            let Some(test_store) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &test_store.store;
            migrate_store(store).await.expect("migrate");
            let (location_id, run_id) = queued_run(store).await;
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("lease")
                .expect("free lease");
            let offsets = with_database_clock(clock, async {
                let claim = claim_next_run::<FakeHost>(
                    store,
                    &lease,
                    &BTreeMap::new(),
                    (location_id, TARGET),
                )
                .await
                .expect("claim")
                .expect("the queued run");
                let task_process = RunAuthority::TaskProcess {
                    run_id,
                    claim_id: claim.claim_id(),
                };
                let report = |change| FakeChangeRequest {
                    event_id: Uuid::now_v7(),
                    run_id,
                    claim_id: Some(claim.claim_id()),
                    change,
                };
                for batch in [
                    vec![report(FakeChange::Started)],
                    vec![report(FakeChange::Finished {
                        outcome: RunOutcome::Success,
                        reason: "the run built its node".into(),
                        reason_code: None,
                        exit_code: None,
                    })],
                ] {
                    change_run_batch::<FakeHost>(store, (task_process, &batch), None)
                        .await
                        .expect("report");
                }
                event_offsets(store, run_id).await
            })
            .await;
            assert_eq!(
                offsets, test_case.expected_offsets,
                "{}",
                test_case.description
            );
            close_test_store(test_store).await;
        });
    }
}
