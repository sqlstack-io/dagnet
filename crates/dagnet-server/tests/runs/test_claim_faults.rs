//! A claim's write claims, job concurrency slots, log facts and run projection commit together, under the scheduler fence.

use crate::fault_helpers::{install_fault, remove_fault};
use crate::fault_types::TransactionFault;
use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{
    apply, fake_request, projected_run, published_snapshot, queue_fake,
};
use crate::runs::helpers::TARGET;
use crate::runs::monitor_helpers::{expire_lease, logged_events};
use crate::runs::test_types::{ClaimFailureTestCase, FakeChange, FakeChangeRequest, FakeHost};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::declarations::models::JobConcurrencySlots;
use dagnet_server::lost_runs::models::StaleClaimTimeout;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::main::execution::refresh_claim::refresh_claim;
use dagnet_server::runs::models::RunAuthority;
use dagnet_store::store::errors::ControlError;
use std::collections::BTreeMap;
use std::num::NonZeroU32;
use uuid::Uuid;

#[test]
fn given_failures_during_claim_publication_when_retried_then_claims_slots_liveness_facts_and_projection_commit_together()
 {
    let test_cases = [
        ClaimFailureTestCase {
            description: "SQLite rolls back every claim-publication failure window",
            backend: Backend::Sqlite,
            expected_run: 1,
        },
        ClaimFailureTestCase {
            description: "PostgreSQL rolls back every claim-publication failure window",
            backend: Backend::Postgres,
            expected_run: 1,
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
            let mut input = fake_request(scope, 1, 1, &["customers", "orders"]);
            let one = NonZeroU32::new(1).expect("positive");
            input.job_concurrency_limits.insert(
                "warehouse".into(),
                JobConcurrencySlots {
                    amount: one,
                    limit: NonZeroU32::new(100).expect("positive"),
                },
            );
            queue_fake(store, std::slice::from_ref(&input)).await;
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            let limits = BTreeMap::from([("warehouse".into(), one)]);
            let before = (logged_events(store).await, projected_run(store, 1).await);
            for (table, operation) in [
                ("dgn_write_claims", "INSERT"),
                ("dgn_concurrency_slots", "INSERT"),
                ("dgn_lifecycle_event_log", "INSERT"),
                ("dgn_runs", "UPDATE"),
            ] {
                let point = TransactionFault {
                    description: "claim publication failure",
                    table,
                    operation,
                    condition: "",
                    sqlite_body: "SELECT RAISE(ABORT,'injected claim failure')",
                    postgres_body: "RAISE EXCEPTION 'injected claim failure'",
                };
                install_fault(store, &point).await;
                let failed = claim_next_run::<FakeHost>(store, &lease, &limits, None)
                    .await
                    .is_err();
                remove_fault(store, &point).await;
                assert_eq!(
                    (
                        failed,
                        logged_events(store).await,
                        projected_run(store, 1).await
                    ),
                    (true, before.0.clone(), before.1.clone()),
                    "{}: a failure at {table} {operation} rolls the whole claim back",
                    test_case.description
                );
            }
            let expiry = TransactionFault {
                description: "claim fence expires before commit",
                table: "dgn_runs",
                operation: "UPDATE",
                condition: "WHEN NEW.worker_instance IS NOT NULL AND OLD.worker_instance IS NULL",
                sqlite_body: "UPDATE dgn_scheduler_lease SET expires_at='2000-01-01T00:00:00.000000Z'",
                postgres_body: "UPDATE dgn_scheduler_lease SET expires_at='2000-01-01T00:00:00.000000Z'",
            };
            install_fault(store, &expiry).await;
            let fenced = claim_next_run::<FakeHost>(store, &lease, &limits, None).await;
            remove_fault(store, &expiry).await;
            assert!(
                matches!(fenced, Err(ControlError::Fenced(_))),
                "{}: {}",
                test_case.description,
                expiry.description
            );
            let claim = claim_next_run::<FakeHost>(store, &lease, &limits, None)
                .await
                .expect("retry the whole claim")
                .expect("no leaked claims or slots");
            assert_eq!(
                (claim.request.run_id, &claim.request.selection),
                (Uuid::from_u128(test_case.expected_run), &input.selection),
                "{}",
                test_case.description
            );
            assert!(
                claim_next_run::<FakeHost>(store, &lease, &limits, None)
                    .await
                    .expect("claim again")
                    .is_none(),
                "{}: a claimed run is not launched twice",
                test_case.description
            );
            expire_lease(store).await;
            let next = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("take over")
                .expect("new leader");
            let launched = FakeChangeRequest {
                event_id: Uuid::now_v7(),
                run_id: input.run_id,
                claim_id: Some(claim.claim_id),
                change: FakeChange::Launched {
                    container_id: Some("synthetic-orders-run-process".into()),
                },
            };
            assert!(
                matches!(
                    apply(store, RunAuthority::Scheduler(&lease), &launched).await,
                    Err(ControlError::Fenced(_))
                ),
                "{}: a former leader cannot acknowledge a launch after takeover",
                test_case.description
            );
            assert!(
                apply(store, RunAuthority::Scheduler(&next), &launched)
                    .await
                    .expect("successor reconciles the existing claim"),
                "{}",
                test_case.description
            );
            assert!(
                !refresh_claim::<FakeHost>(
                    (store, store),
                    (input.run_id, claim.claim_id),
                    StaleClaimTimeout::default()
                )
                .await
                .expect("run processes stay alive through scheduler failover")
                .cancel_requested,
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
