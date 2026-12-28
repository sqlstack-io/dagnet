//! Monitoring passes mark silent task processes' runs unresponsive under the scheduler fence, in bounded atomic turns, without surrendering their write claims.

use crate::fault_helpers::{install_fault, remove_fault};
use crate::fault_types::TransactionFault;
use crate::runs::claims_helpers::{apply, fake_request, hold_lease, node_keys, queue_fake, report};
use crate::runs::monitor_helpers::{
    age_heartbeat, count_of, expire_lease, logged_events, monitor_turn_cost, silent_runs, statuses,
};
use crate::runs::takeover_helpers::{setup, start_run};
use crate::runs::test_types::{
    FakeChange, FakeChangeRequest, FakeHost, MonitorBacklogTestCase, MonitorTurnTestCase,
    RunMonitorTestCase,
};
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::groups::models::RunStatus;
use dagnet_server::lost_runs::models::StaleClaimTimeout;
use dagnet_server::runs::main::execution::change_run_batch::change_run_batch;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::main::execution::monitor_runs::monitor_runs;
use dagnet_server::runs::main::execution::refresh_claim::refresh_claim;
use dagnet_server::runs::models::{RunAuthority, RunOutcome, RunReasonCode};
use dagnet_store::store::errors::ControlError;
use std::collections::BTreeMap;
use uuid::Uuid;

#[test]
fn given_silent_and_live_task_processes_when_monitoring_then_fenced_atomic_facts_retain_claims_and_allow_recovery()
 {
    let test_cases = [
        RunMonitorTestCase {
            description: "SQLite observes only running task processes with expired heartbeats",
            backend: Backend::Sqlite,
            expected_statuses: [
                RunStatus::Unresponsive,
                RunStatus::Running,
                RunStatus::Launched,
                RunStatus::Failed,
                RunStatus::Queued,
            ],
        },
        RunMonitorTestCase {
            description: "PostgreSQL observes only running task processes with expired heartbeats",
            backend: Backend::Postgres,
            expected_statuses: [
                RunStatus::Unresponsive,
                RunStatus::Running,
                RunStatus::Launched,
                RunStatus::Failed,
                RunStatus::Queued,
            ],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            let (elected, scope, _) = setup(store).await;
            let lease = hold_lease(store, elected).await;
            let silent = start_run(store, &lease, (scope, 1, &["orders"])).await;
            start_run(store, &lease, (scope, 2, &["customers"])).await;
            queue_fake(store, &[fake_request(scope, 3, 0, &["inventory"])]).await;
            let launching = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), None)
                .await
                .expect("claim")
                .expect("launching");
            let launched = FakeChangeRequest {
                event_id: Uuid::now_v7(),
                run_id: launching.request.run_id,
                claim_id: Some(launching.claim_id),
                change: FakeChange::Launched {
                    container_id: Some("orders-task-process".into()),
                },
            };
            apply(store, RunAuthority::Scheduler(&lease), &launched)
                .await
                .expect("sandbox worker acknowledges");
            let failed = start_run(store, &lease, (scope, 4, &["products"])).await;
            report(
                store,
                &failed,
                FakeChange::Finished {
                    outcome: RunOutcome::Failed,
                    reason: "task process failed".into(),
                    reason_code: None,
                    exit_code: Some(1),
                },
            )
            .await;
            queue_fake(store, &[fake_request(scope, 5, 0, &["orders"])]).await;
            age_heartbeat(store, 1, 50).await;
            age_heartbeat(store, 3, 50).await;
            let before = logged_events(store).await;
            let projection = statuses(store, scope.0).await;
            let fault = TransactionFault {
                description: "monitor projection failure rolls back the observation",
                table: "dgn_runs",
                operation: "UPDATE",
                condition: "",
                sqlite_body: "SELECT RAISE(ABORT,'injected monitor failure')",
                postgres_body: "RAISE EXCEPTION 'injected monitor failure'",
            };
            install_fault(store, &fault).await;
            assert!(
                monitor_runs::<FakeHost>(store, &lease).await.is_err(),
                "{}: {}",
                test_case.description,
                fault.description
            );
            remove_fault(store, &fault).await;
            assert_eq!(
                (logged_events(store).await, statuses(store, scope.0).await),
                (before.clone(), projection),
                "{}: a failed pass records and projects nothing",
                test_case.description
            );
            age_heartbeat(store, 2, 5).await;
            assert_eq!(
                (
                    monitor_runs::<FakeHost>(store, &lease)
                        .await
                        .expect("monitor"),
                    statuses(store, scope.0).await
                ),
                (1, test_case.expected_statuses),
                "{}",
                test_case.description
            );
            let recorded = logged_events(store).await;
            assert_eq!(
                recorded[before.len()..],
                [(
                    "run_unresponsive".to_owned(),
                    silent.request.run_id.to_string()
                )],
                "{}: the silent run's log records it once",
                test_case.description
            );
            assert_eq!(
                (
                    monitor_runs::<FakeHost>(store, &lease)
                        .await
                        .expect("repeat"),
                    logged_events(store).await
                ),
                (0, recorded.clone()),
                "{}: a repeated pass marks nothing again",
                test_case.description
            );
            let recovered = refresh_claim::<FakeHost>(
                (store, store),
                (silent.request.run_id, silent.claim_id),
                StaleClaimTimeout::default(),
            )
            .await
            .expect("task process recovers");
            assert_eq!(
                (
                    recovered.cancel_requested,
                    statuses(store, scope.0).await[0]
                ),
                (false, RunStatus::Running),
                "{}: a heartbeat brings the run back",
                test_case.description
            );
            age_heartbeat(store, 1, 50).await;
            assert_eq!(
                monitor_runs::<FakeHost>(store, &lease)
                    .await
                    .expect("new heartbeat loss"),
                1,
                "{}: a second silence is a new observation",
                test_case.description
            );
            let events = logged_events(store).await;
            assert_eq!(
                (
                    count_of(&events, "run_unresponsive"),
                    count_of(&events, "run_recovered")
                ),
                (2, 1),
                "{}",
                test_case.description
            );
            expire_lease(store).await;
            assert!(
                matches!(
                    monitor_runs::<FakeHost>(store, &lease).await,
                    Err(ControlError::Fenced(_))
                ),
                "{}: an expired lease monitors nothing",
                test_case.description
            );
            assert_eq!(
                logged_events(store).await,
                events,
                "{}: a fenced pass records nothing",
                test_case.description
            );
            let successor = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("takeover")
                .expect("successor");
            let waiting = claim_next_run::<FakeHost>(store, &successor, &BTreeMap::new(), None)
                .await
                .expect("claim after takeover")
                .expect("a run writing a held node is admitted");
            assert_eq!(
                (
                    waiting.request.run_id,
                    refresh_claim::<FakeHost>(
                        (store, store),
                        (waiting.request.run_id, waiting.claim_id),
                        StaleClaimTimeout::default(),
                    )
                    .await
                    .expect("waiting heartbeat")
                    .waiting_nodes
                ),
                (Uuid::from_u128(5), node_keys(&["orders"])),
                "{}: write claims stay held after heartbeat loss and a new leader",
                test_case.description
            );
            let lost = |key: &str, change: FakeChange| FakeChangeRequest {
                event_id: Uuid::new_v5(&silent.claim_id, key.as_bytes()),
                run_id: silent.request.run_id,
                claim_id: Some(silent.claim_id),
                change,
            };
            change_run_batch::<FakeHost>(
                store,
                (
                    RunAuthority::Scheduler(&successor),
                    &[
                        lost(
                            "worker-lost",
                            FakeChange::TaskProcessLost {
                                task_process_id: silent.claim_id,
                                exit_code: None,
                            },
                        ),
                        lost(
                            "finished",
                            FakeChange::Finished {
                                outcome: RunOutcome::Failed,
                                reason: "task process lost".into(),
                                reason_code: Some(RunReasonCode::TaskProcessLost),
                                exit_code: None,
                            },
                        ),
                    ],
                ),
                None,
            )
            .await
            .expect("lost task process");
            assert_eq!(
                (
                    count_of(&logged_events(store).await, "run_worker_lost"),
                    statuses(store, scope.0).await[0]
                ),
                (1, RunStatus::Failed),
                "{}: the new leader ends the silent run as lost",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_silent_task_process_backlog_when_monitoring_then_each_pass_marks_one_bounded_page_until_drained()
 {
    let test_cases = [
        MonitorBacklogTestCase {
            description: "SQLite drains more than one monitor page",
            backend: Backend::Sqlite,
            run_count: 105,
            expected_batches: [100, 5, 0],
        },
        MonitorBacklogTestCase {
            description: "PostgreSQL drains more than one monitor page",
            backend: Backend::Postgres,
            run_count: 105,
            expected_batches: [100, 5, 0],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            let (lease, _) = silent_runs(store, test_case.run_count).await;
            let mut batches = [0; 3];
            for batch in &mut batches {
                *batch = monitor_runs::<FakeHost>(store, &lease)
                    .await
                    .expect("monitor batch");
            }
            assert_eq!(
                (
                    batches,
                    count_of(&logged_events(store).await, "run_unresponsive")
                ),
                (test_case.expected_batches, test_case.run_count),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_10_or_100_silent_task_processes_when_monitoring_then_each_writer_turn_issues_the_same_statements()
 {
    let test_cases = [
        MonitorTurnTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            stale: (10, 100),
            expected_marked: (10, 100),
        },
        MonitorTurnTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            stale: (10, 100),
            expected_marked: (10, 100),
        },
    ];
    for test_case in test_cases {
        let Some(((few, few_per_turn), (many, many_per_turn))) = run(async {
            Some((
                monitor_turn_cost(test_case.backend, test_case.stale.0).await?,
                monitor_turn_cost(test_case.backend, test_case.stale.1).await?,
            ))
        }) else {
            continue;
        };
        assert_eq!(
            (few, many),
            test_case.expected_marked,
            "{}: one pass marks every silent task process up to its batch",
            test_case.description
        );
        assert_eq!(
            many_per_turn, few_per_turn,
            "{}: a writer turn marking 100 silent task processes' runs issues the statements one marking 10 does",
            test_case.description
        );
    }
}
