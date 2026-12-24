//! An operator's cancellation of unclaimed work is one atomic terminal fact that keeps who asked and stops the run from launching.

use crate::fault_helpers::{install_fault, remove_fault};
use crate::fault_types::TransactionFault;
use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{
    fake_request, projected_run, published_snapshot, queue_fake, run_event_types,
};
use crate::runs::helpers::TARGET;
use crate::runs::test_types::{FakeChange, FakeChangeRequest, FakeHost, OperatorCancelTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::runs::main::execution::change_run_batch::change_run_batch;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::models::RunAuthority;
use serde_json::json;
use std::collections::BTreeMap;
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
