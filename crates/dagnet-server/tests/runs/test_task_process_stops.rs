//! A cancelled run's listing says how the server stopped its task process: the SIGTERM, its grace, the SIGKILL and the exit code it ended the run with.

use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{
    apply, fake_request, listed_runs, published_snapshot, queue_fake,
};
use crate::runs::helpers::TARGET;
use crate::runs::test_types::{FakeChange, FakeChangeRequest, FakeHost, TaskProcessStopTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::groups::models::RunStatus;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::models::{RunAuthority, RunOutcome, RunReasonCode};
use dagnet_server::runs::types::{RunsListing, TaskProcessClaim};
use dagnet_server::task_process::models::TaskProcessSignal;
use serde_json::json;
use std::collections::BTreeMap;
use uuid::Uuid;

#[test]
fn given_a_cancelled_run_whose_task_process_was_signalled_when_runs_are_listed_then_it_says_how_its_task_process_stopped()
 {
    let expected_stop = json!({"sigterm_at": "2031-01-01T00:00:10Z", "grace_seconds": 60,
        "sigkill_at": "2031-01-01T00:01:10Z", "exit_code": 137});
    let test_cases = [
        TaskProcessStopTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_stop: expected_stop.clone(),
        },
        TaskProcessStopTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_stop,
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
            queue_fake(store, &[fake_request(scope, 1, 0, &["orders"])]).await;
            let claim = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), None)
                .await
                .expect("claim")
                .expect("available");
            queue_fake(store, &[fake_request(scope, 2, 0, &["customers"])]).await;
            let operator = AuditContext {
                actor: "test-operator".into(),
                granting_role: "operator".into(),
                request_id: Uuid::now_v7(),
                ip_address: None,
            };
            for run_id in [claim.request.run_id, Uuid::from_u128(2)] {
                let cancel = FakeChangeRequest {
                    event_id: Uuid::now_v7(),
                    run_id,
                    claim_id: None,
                    change: FakeChange::CancelRequested {
                        actor: operator.actor.clone(),
                        reason: "Stop the orders build".into(),
                    },
                };
                apply(store, RunAuthority::Operator(&operator), &cancel)
                    .await
                    .expect("cancel");
            }
            let scheduler = |change| FakeChangeRequest {
                event_id: Uuid::now_v7(),
                run_id: claim.request.run_id,
                claim_id: Some(claim.claim_id()),
                change,
            };
            for (signal, at) in [
                (TaskProcessSignal::Terminate, "2031-01-01T00:00:10Z"),
                (TaskProcessSignal::Kill, "2031-01-01T00:01:10Z"),
            ] {
                let signalled = scheduler(FakeChange::TaskProcessSignalled {
                    signal,
                    at: at.parse().expect("time"),
                    grace_seconds: 60,
                });
                apply(store, RunAuthority::Scheduler(&lease), &signalled)
                    .await
                    .expect("record the signal");
            }
            let finished = scheduler(FakeChange::Finished {
                outcome: RunOutcome::Cancelled,
                reason: "the task process was killed after its grace period".into(),
                reason_code: Some(RunReasonCode::Cancelled),
                exit_code: Some(137),
            });
            apply(store, RunAuthority::Scheduler(&lease), &finished)
                .await
                .expect("end the run");
            let listed: BTreeMap<Uuid, _> =
                listed_runs(store, location, RunsListing::Newest(100, None))
                    .await
                    .0
                    .into_iter()
                    .map(|run| (run.run_id, (run.status, json!(run.task_process_stop))))
                    .collect();
            assert_eq!(
                listed,
                BTreeMap::from([
                    (
                        claim.request.run_id,
                        (RunStatus::Cancelled, test_case.expected_stop.clone())
                    ),
                    (Uuid::from_u128(2), (RunStatus::Cancelled, json!(null))),
                ]),
                "{}: the signalled run's stop survives its end; a run cancelled before launch had no task process to stop",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
