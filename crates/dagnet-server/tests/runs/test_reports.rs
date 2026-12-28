//! A claimed task process's reports are each one atomic fact: a failure between writes leaves no trace, a retry is no change, and only the run's own task process, the scheduler or a named operator may make each kind of change.

use crate::fault_helpers::{install_fault, remove_fault};
use crate::fault_types::TransactionFault;
use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{
    apply, fake_request, holders, node_rows, projected_run, published_snapshot, queue_fake,
    run_event_types,
};
use crate::runs::helpers::TARGET;
use crate::runs::test_types::{AtomicReportsTestCase, FakeChange, FakeChangeRequest, FakeHost};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::main::liveness::observe_run::observe_run;
use dagnet_server::runs::models::{NodeOutcome, RunAuthority, RunOutcome};
use dagnet_server::runs::types::TaskProcessClaim;
use std::collections::BTreeMap;
use uuid::Uuid;

#[test]
fn given_a_claimed_task_process_when_reports_are_retried_and_fail_between_writes_then_facts_outcomes_and_claims_are_atomic()
 {
    let test_cases = [
        AtomicReportsTestCase {
            description: "SQLite keeps facts, outcomes and claims atomic through failed writes",
            backend: Backend::Sqlite,
            expected_status: "failed",
        },
        AtomicReportsTestCase {
            description: "PostgreSQL keeps facts, outcomes and claims atomic through failed writes",
            backend: Backend::Postgres,
            expected_status: "failed",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let location = create_location(store, "orders", "tester")
                .await
                .expect("location");
            let scope = (
                location,
                published_snapshot(store, (location, TARGET)).await,
            );
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            queue_fake(
                store,
                &[
                    fake_request(scope, 1, 2, &["customers", "orders"]),
                    fake_request(scope, 2, 1, &["customers", "orders"]),
                ],
            )
            .await;
            let claim = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), None)
                .await
                .expect("claim")
                .expect("available");
            let task_process = RunAuthority::TaskProcess {
                run_id: claim.request.run_id,
                claim_id: claim.claim_id(),
            };
            let report = |change| FakeChangeRequest {
                event_id: Uuid::now_v7(),
                run_id: claim.request.run_id,
                claim_id: Some(claim.claim_id()),
                change,
            };
            let operator = AuditContext {
                actor: "test-operator".into(),
                granting_role: "operator".into(),
                request_id: Uuid::now_v7(),
                ip_address: None,
            };
            let other_task_process = RunAuthority::TaskProcess {
                run_id: Uuid::from_u128(2),
                claim_id: Uuid::now_v7(),
            };
            let started = report(FakeChange::Started);
            let refused = [
                apply(store, other_task_process, &started).await.is_err(),
                apply(store, RunAuthority::Operator(&operator), &started)
                    .await
                    .is_err(),
            ];
            assert_eq!(
                refused,
                [true, true],
                "{}: only the run's own task process starts it",
                test_case.description
            );
            assert_eq!(
                [
                    apply(store, task_process, &started)
                        .await
                        .expect("start before the sandbox worker acknowledges"),
                    apply(store, task_process, &started)
                        .await
                        .expect("identical retry"),
                ],
                [true, false],
                "{}",
                test_case.description
            );
            apply(
                store,
                RunAuthority::Scheduler(&lease),
                &report(FakeChange::Launched {
                    container_id: Some("synthetic-orders-task-process".into()),
                }),
            )
            .await
            .expect("late sandbox worker acknowledgement");
            assert_eq!(
                projected_run(store, 1).await.0,
                "running",
                "{}: a late launch acknowledgement keeps the run running",
                test_case.description
            );
            let launch_failed = report(FakeChange::LaunchFailed {
                code: "docker_launch_failed".into(),
            });
            let wrong_claim = FakeChangeRequest {
                claim_id: Some(Uuid::now_v7()),
                ..launch_failed.clone()
            };
            assert_eq!(
                [
                    apply(store, task_process, &launch_failed).await.is_err(),
                    apply(store, RunAuthority::Operator(&operator), &launch_failed)
                        .await
                        .is_err(),
                    apply(store, RunAuthority::Scheduler(&lease), &wrong_claim)
                        .await
                        .is_err(),
                ],
                [true, true, true],
                "{}: only the scheduler reports its own claim's launch failing",
                test_case.description
            );
            let success = report(FakeChange::Finished {
                outcome: RunOutcome::Success,
                reason: "task process complete".into(),
                reason_code: None,
                exit_code: None,
            });
            assert!(
                apply(store, task_process, &success).await.is_err(),
                "{}: unfinished nodes cannot be marked successful",
                test_case.description
            );
            for (node, outcome) in [
                ("customers", NodeOutcome::Success),
                ("orders", NodeOutcome::Failed),
            ] {
                apply(
                    store,
                    task_process,
                    &report(FakeChange::NodeStarted {
                        node_key: node.into(),
                    }),
                )
                .await
                .expect("node started");
                let completed = report(FakeChange::NodeFinished {
                    node_key: node.into(),
                    outcome,
                    error_message: None,
                    phase: None,
                    skipped_because_of: None,
                    error_code: None,
                });
                let before = (node_rows(store, 1).await, run_event_types(store, 1).await);
                for table in ["dgn_run_nodes", "dgn_runs"] {
                    let point = TransactionFault {
                        description: "a failed node projection or counter",
                        table,
                        operation: "UPDATE",
                        condition: "",
                        sqlite_body: "SELECT RAISE(ABORT,'injected node failure')",
                        postgres_body: "RAISE EXCEPTION 'injected node failure'",
                    };
                    install_fault(store, &point).await;
                    let failed = apply(store, task_process, &completed).await.is_err();
                    remove_fault(store, &point).await;
                    assert_eq!(
                        (
                            failed,
                            (node_rows(store, 1).await, run_event_types(store, 1).await)
                        ),
                        (true, before.clone()),
                        "{}: {} at {table} rolls back the node's fact",
                        test_case.description,
                        point.description
                    );
                }
                assert_eq!(
                    [
                        apply(store, task_process, &completed)
                            .await
                            .expect("node finished"),
                        apply(store, task_process, &completed)
                            .await
                            .expect("node report retry"),
                    ],
                    [true, false],
                    "{}",
                    test_case.description
                );
            }
            assert!(
                apply(store, task_process, &success).await.is_err(),
                "{}: mixed node outcomes fail the run, not succeed it",
                test_case.description
            );
            let failed = report(FakeChange::Finished {
                outcome: RunOutcome::Failed,
                reason: "independent customer work completed".into(),
                reason_code: None,
                exit_code: None,
            });
            let before = run_event_types(store, 1).await;
            let claimed = BTreeMap::from([("customers".to_owned(), 1), ("orders".to_owned(), 1)]);
            for (table, operation) in [
                ("dgn_lifecycle_event_log", "INSERT"),
                ("dgn_runs", "UPDATE"),
                ("dgn_write_claims", "DELETE"),
            ] {
                let point = TransactionFault {
                    description: "a failed terminal write",
                    table,
                    operation,
                    condition: "",
                    sqlite_body: "SELECT RAISE(ABORT,'injected terminal failure')",
                    postgres_body: "RAISE EXCEPTION 'injected terminal failure'",
                };
                install_fault(store, &point).await;
                let refused = apply(store, task_process, &failed).await.is_err();
                remove_fault(store, &point).await;
                assert_eq!(
                    (
                        refused,
                        run_event_types(store, 1).await,
                        holders(store).await
                    ),
                    (true, before.clone(), claimed.clone()),
                    "{}: {} at {table} rolls back the whole transition",
                    test_case.description,
                    point.description
                );
            }
            apply(
                store,
                RunAuthority::Scheduler(&lease),
                &report(FakeChange::Unresponsive),
            )
            .await
            .expect("the monitor records a lost heartbeat");
            let cancel = report(FakeChange::CancelRequested {
                actor: "test-operator".into(),
                reason: "Stop the orders build".into(),
            });
            assert!(
                apply(store, task_process, &cancel).await.is_err(),
                "{}: a task process cannot impersonate an operator",
                test_case.description
            );
            for (node_key, grace_seconds) in [("orders", 600), ("customers", 30)] {
                apply(
                    store,
                    task_process,
                    &report(FakeChange::NodeStopping {
                        node_key: node_key.into(),
                        grace_seconds,
                    }),
                )
                .await
                .expect("the task process reports a stopping step");
            }
            let reported_at = chrono::Utc::now();
            let stopping_until = observe_run::<FakeChangeRequest>(store, claim.request.run_id)
                .await
                .expect("observe the stopping run")
                .stopping_until
                .expect("a stopping run waits for its steps' grace");
            let left = (stopping_until - reported_at).num_seconds();
            assert!(
                (590..=600).contains(&left),
                "{}: the longest grace decides, not the latest report: {left}s left",
                test_case.description
            );
            apply(store, RunAuthority::Operator(&operator), &cancel)
                .await
                .expect("record the cancellation");
            assert_eq!(
                holders(store).await,
                claimed,
                "{}: a cancel request does not release an executing run's nodes",
                test_case.description
            );
            assert_eq!(
                [
                    apply(store, task_process, &failed)
                        .await
                        .expect("the terminal report releases the nodes"),
                    apply(store, task_process, &failed)
                        .await
                        .expect("terminal retry"),
                ],
                [true, false],
                "{}",
                test_case.description
            );
            let changed = FakeChangeRequest {
                change: FakeChange::Finished {
                    outcome: RunOutcome::Success,
                    reason: "changed retry".into(),
                    reason_code: None,
                    exit_code: None,
                },
                ..failed.clone()
            };
            assert!(
                apply(store, task_process, &changed).await.is_err(),
                "{}: a retry under the same ID with another outcome conflicts",
                test_case.description
            );
            assert_eq!(
                (projected_run(store, 1).await.0, holders(store).await),
                (test_case.expected_status.to_owned(), BTreeMap::new()),
                "{}: the ended run holds no nodes",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
