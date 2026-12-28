//! An operator's cancellation of unclaimed work is one atomic terminal fact that keeps who asked and stops the run from launching, and a task process ends a run only with the outcome its node facts give.

use crate::fault_helpers::{install_fault, remove_fault};
use crate::fault_types::TransactionFault;
use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{
    fake_request, projected_run, published_snapshot, queue_fake, run_event_types, stored_status,
};
use crate::runs::helpers::TARGET;
use crate::runs::test_types::{
    FakeChange, FakeChangeRequest, FakeHost, OperatorCancelTestCase, RunVerdictTestCase,
};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::runs::main::execution::change_run_batch::change_run_batch;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::main::execution::run_verdict::run_verdict;
use dagnet_server::runs::models::{NodeOutcome, RunAuthority, RunOutcome};
use dagnet_server::runs::types::TaskProcessClaim;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

#[test]
fn given_unclaimed_work_when_an_operator_cancels_then_a_terminal_fact_prevents_launch_and_preserves_the_actor()
 {
    let test_cases = [
        OperatorCancelTestCase {
            description: "SQLite cancellation before launch preserves the operator and terminal fact",
            backend: Backend::Sqlite,
            expected_status: "cancelled",
        },
        OperatorCancelTestCase {
            description: "PostgreSQL cancellation before launch preserves the operator and terminal fact",
            backend: Backend::Postgres,
            expected_status: "cancelled",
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
            queue_fake(store, &[fake_request(scope, 1, 0, &["orders"])]).await;
            let cancel = |reason: &str| FakeChangeRequest {
                event_id: Uuid::from_u128(100),
                run_id: Uuid::from_u128(1),
                claim_id: None,
                change: FakeChange::CancelRequested {
                    actor: "test-operator".into(),
                    reason: reason.into(),
                },
            };
            let operator = AuditContext {
                actor: "test-operator".into(),
                granting_role: "operator".into(),
                request_id: Uuid::now_v7(),
                ip_address: None,
            };
            let other = AuditContext {
                actor: "another-operator".into(),
                ..operator.clone()
            };
            let request = [cancel("Cancel queued orders")];
            assert!(
                change_run_batch::<FakeHost>(
                    store,
                    (RunAuthority::Operator(&other), &request),
                    None
                )
                .await
                .is_err(),
                "{}: an operator cannot cancel in another's name",
                test_case.description
            );
            let point = TransactionFault {
                description: "a failed projection rolls back the cancellation's facts",
                table: "dgn_runs",
                operation: "UPDATE",
                condition: "",
                sqlite_body: "SELECT RAISE(ABORT,'injected cancellation failure')",
                postgres_body: "RAISE EXCEPTION 'injected cancellation failure'",
            };
            install_fault(store, &point).await;
            assert!(
                change_run_batch::<FakeHost>(
                    store,
                    (RunAuthority::Operator(&operator), &request),
                    None
                )
                .await
                .is_err(),
                "{}",
                point.description
            );
            remove_fault(store, &point).await;
            assert_eq!(
                (
                    projected_run(store, 1).await.0,
                    run_event_types(store, 1).await
                ),
                (
                    "queued".to_owned(),
                    vec!["run_requested".to_owned(), "run_queued".to_owned()]
                ),
                "{}: {}",
                test_case.description,
                point.description
            );
            assert_eq!(
                change_run_batch::<FakeHost>(
                    store,
                    (RunAuthority::Operator(&operator), &request),
                    None
                )
                .await
                .expect("cancel before launch"),
                [true],
                "{}",
                test_case.description
            );
            assert_eq!(
                change_run_batch::<FakeHost>(
                    store,
                    (RunAuthority::Operator(&operator), &request),
                    None
                )
                .await
                .expect("retry the cancellation"),
                [false],
                "{}: a retry is no change",
                test_case.description
            );
            assert!(
                change_run_batch::<FakeHost>(
                    store,
                    (
                        RunAuthority::Operator(&operator),
                        &[cancel("Different cancellation reason")]
                    ),
                    None
                )
                .await
                .is_err(),
                "{}: a retry's identity includes the reason",
                test_case.description
            );
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            assert!(
                claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), None)
                    .await
                    .expect("claim")
                    .is_none(),
                "{}: cancelled work cannot launch",
                test_case.description
            );
            assert_eq!(
                projected_run(store, 1).await,
                (
                    test_case.expected_status.to_owned(),
                    json!({"cancelled": 1})
                ),
                "{}",
                test_case.description
            );
            assert_eq!(
                run_event_types(store, 1).await,
                [
                    "run_requested",
                    "run_queued",
                    "run_cancel_requested",
                    "run_terminated"
                ],
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_node_facts_when_a_task_process_finishes_then_the_server_accepts_only_the_outcome_the_task_process_derives()
 {
    let test_cases = [
        RunVerdictTestCase {
            description: "an asset that skipped itself leaves the run successful",
            run_number: 10,
            nodes: [
                ("customers", NodeOutcome::Success, None),
                ("orders", NodeOutcome::Skipped, None),
            ],
            expected_outcome: RunOutcome::Success,
            expected_reason: None,
            expected_refused: RunOutcome::Warn,
        },
        RunVerdictTestCase {
            description: "a node skipped below one that skipped itself leaves the run successful",
            run_number: 11,
            nodes: [
                ("customers", NodeOutcome::Skipped, None),
                ("orders", NodeOutcome::Skipped, Some("customers")),
            ],
            expected_outcome: RunOutcome::Success,
            expected_reason: None,
            expected_refused: RunOutcome::Warn,
        },
        RunVerdictTestCase {
            description: "a node a failed sibling member blocked fails the run and names the blocker",
            run_number: 12,
            nodes: [
                ("customers", NodeOutcome::Success, None),
                ("orders", NodeOutcome::Skipped, Some("inventory")),
            ],
            expected_outcome: RunOutcome::Failed,
            expected_reason: Some("orders was blocked by inventory, which failed"),
            expected_refused: RunOutcome::Success,
        },
    ];
    run(async {
        let Some(fixture) = open_test_store(Backend::Sqlite).await else {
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
        for test_case in &test_cases {
            queue_fake(
                store,
                &[fake_request(
                    scope,
                    test_case.run_number,
                    1,
                    &["customers", "orders"],
                )],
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
            let mut reports = vec![report(FakeChange::Started)];
            reports.extend(test_case.nodes.iter().map(|(node, outcome, cause)| {
                report(FakeChange::NodeFinished {
                    node_key: (*node).into(),
                    outcome: *outcome,
                    error_message: None,
                    phase: None,
                    skipped_because_of: cause.map(str::to_owned),
                    error_code: None,
                })
            }));
            change_run_batch::<FakeHost>(store, (task_process, &reports), None)
                .await
                .expect("node facts");
            let facts: BTreeMap<String, (NodeOutcome, Option<String>)> = test_case
                .nodes
                .iter()
                .map(|(node, outcome, cause)| {
                    ((*node).to_owned(), (*outcome, cause.map(str::to_owned)))
                })
                .collect();
            let (outcome, reason) = run_verdict(&facts, &BTreeSet::new());
            assert_eq!(
                (outcome, reason.as_deref()),
                (test_case.expected_outcome, test_case.expected_reason),
                "{}",
                test_case.description
            );
            let finished = |outcome| {
                report(FakeChange::Finished {
                    outcome,
                    reason: reason.clone().unwrap_or_else(|| "completed".into()),
                    reason_code: None,
                    exit_code: None,
                })
            };
            assert!(
                change_run_batch::<FakeHost>(
                    store,
                    (task_process, &[finished(test_case.expected_refused)]),
                    None
                )
                .await
                .is_err(),
                "{}: the server refuses {:?}",
                test_case.description,
                test_case.expected_refused
            );
            change_run_batch::<FakeHost>(store, (task_process, &[finished(outcome)]), None)
                .await
                .expect("the derived outcome");
            assert_eq!(
                stored_status(store, test_case.run_number).await,
                (
                    test_case.expected_outcome.as_str().to_owned(),
                    test_case.expected_reason.unwrap_or("completed").to_owned()
                ),
                "{}",
                test_case.description
            );
        }
        close_test_store(fixture).await;
    });
}
