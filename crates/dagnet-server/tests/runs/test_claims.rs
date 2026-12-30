//! Claims reserve only the dispatching scope, take the free nodes a run writes, and pass a released node to its earliest waiter.

use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{
    event_count, fake_request, hold_lease, holders, lose, published_snapshot, queue_fake, runs_in,
    waiters,
};
use crate::runs::helpers::TARGET;
use crate::runs::test_types::{
    BacklogClaimTestCase, FakeClaim, FakeHost, PriorityClaimsTestCase, ScopedClaimTestCase,
};
use crate::store_helpers::{
    close_store, close_test_store, migrate_store, open_store, open_test_store, run,
};
use crate::store_test_types::Backend;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::runs::constants::{RUN_CLAIMED_EVENT, RUN_TERMINATED_EVENT};
use dagnet_server::runs::main::claims::list_run_claims::list_run_claims;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_store::store::testing::STATEMENTS;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

#[test]
fn given_higher_priority_work_for_other_scopes_when_a_local_sandbox_worker_claims_then_only_its_location_and_target_are_reserved()
 {
    let test_cases = [
        ScopedClaimTestCase {
            description: "SQLite local dispatch cannot reserve another location or target",
            backend: Backend::Sqlite,
            expected_selected_run: 1,
            expected_unscoped_run: 3,
        },
        ScopedClaimTestCase {
            description: "PostgreSQL local dispatch cannot reserve another location or target",
            backend: Backend::Postgres,
            expected_selected_run: 1,
            expected_unscoped_run: 3,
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
            let other = create_location(store, "inventory", "tester")
                .await
                .expect("other location");
            let snapshot = published_snapshot(store, (location, TARGET)).await;
            let other_snapshot = published_snapshot(store, (other, TARGET)).await;
            let secondary = published_snapshot(store, (location, "secondary")).await;
            let wanted = fake_request((location, snapshot), 1, 0, &["orders"]);
            let mut other_target = fake_request((location, secondary), 2, 10, &["orders"]);
            other_target.target = "secondary".into();
            let other_location = fake_request((other, other_snapshot), 3, 20, &["orders"]);
            queue_fake(store, &[wanted, other_target, other_location]).await;
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            let claim =
                claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), (location, TARGET))
                    .await
                    .expect("scoped claim")
                    .expect("matching work");
            assert_eq!(
                claim.request.run_id,
                Uuid::from_u128(test_case.expected_selected_run),
                "{}",
                test_case.description
            );
            let recovered: Vec<Uuid> =
                list_run_claims::<FakeClaim>(store, (location, TARGET), None)
                    .await
                    .expect("recover the claim")
                    .iter()
                    .map(|recovered| recovered.request.run_id)
                    .collect();
            assert_eq!(
                recovered,
                [claim.request.run_id],
                "{}: recovery includes a committed claim before launch",
                test_case.description
            );
            let neighbours = [
                list_run_claims::<FakeClaim>(store, (location, TARGET), Some(claim.request.run_id))
                    .await
                    .expect("page after the claimed run")
                    .len(),
                list_run_claims::<FakeClaim>(store, (other, TARGET), None)
                    .await
                    .expect("neighbouring location")
                    .len(),
                list_run_claims::<FakeClaim>(store, (location, "secondary"), None)
                    .await
                    .expect("neighbouring target")
                    .len(),
            ];
            assert_eq!(
                neighbours,
                [0, 0, 0],
                "{}: nothing else is claimed",
                test_case.description
            );
            assert!(
                claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), (location, TARGET))
                    .await
                    .expect("scope exhausted")
                    .is_none(),
                "{}: the scope has no more work",
                test_case.description
            );
            lose(store, &lease, &claim).await;
            assert!(
                list_run_claims::<FakeClaim>(store, (location, TARGET), None)
                    .await
                    .expect("ended claims")
                    .is_empty(),
                "{}: an ended claim is not recovered",
                test_case.description
            );
            let next = claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), None)
                .await
                .expect("unrestricted claim")
                .expect("other work was not reserved");
            assert_eq!(
                next.request.run_id,
                Uuid::from_u128(test_case.expected_unscoped_run),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_overlapping_priority_queues_when_two_sandbox_workers_claim_then_free_nodes_are_taken_and_released_nodes_pass_in_claim_order()
 {
    let test_cases = [
        PriorityClaimsTestCase {
            description: "SQLite claims take free nodes and hand released ones to the earliest waiter",
            backend: Backend::Sqlite,
            expected_initial_claims: [2, 3],
            expected_claim_events: 5,
            expected_failed_runs: 3,
        },
        PriorityClaimsTestCase {
            description: "PostgreSQL claims take free nodes and hand released ones to the earliest waiter",
            backend: Backend::Postgres,
            expected_initial_claims: [2, 3],
            expected_claim_events: 5,
            expected_failed_runs: 3,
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
                    fake_request(scope, 1, 1, &["orders"]),
                    fake_request(scope, 2, 3, &["orders"]),
                    fake_request(scope, 3, 2, &["products"]),
                ],
            )
            .await;
            let second = open_store(&fixture.address).await.expect("second server");
            let limits = BTreeMap::new();
            let (first, other) = tokio::join!(
                claim_next_run::<FakeHost>(store, &lease, &limits, None),
                claim_next_run::<FakeHost>(&second, &lease, &limits, None)
            );
            let first = first.expect("first claimant").expect("claim available");
            let other = other
                .expect("second claimant")
                .expect("independent claim available");
            assert_eq!(
                BTreeSet::from([
                    first.request.run_id.as_u128(),
                    other.request.run_id.as_u128()
                ]),
                BTreeSet::from(test_case.expected_initial_claims),
                "{}",
                test_case.description
            );
            let waiting = claim_next_run::<FakeHost>(store, &lease, &limits, None)
                .await
                .expect("claim a run writing a held node")
                .expect("a run writing a held node is admitted and waits");
            queue_fake(
                store,
                &[
                    fake_request(scope, 4, 9, &["customers", "orders"]),
                    fake_request(scope, 5, 0, &["customers"]),
                ],
            )
            .await;
            let overlapping = claim_next_run::<FakeHost>(store, &lease, &limits, None)
                .await
                .expect("claim partly held work")
                .expect("partly held work is admitted");
            let later = claim_next_run::<FakeHost>(store, &lease, &limits, None)
                .await
                .expect("claim work behind a fresh holder")
                .expect("work behind a fresh holder is admitted");
            assert_eq!(
                [
                    waiting.request.run_id,
                    overlapping.request.run_id,
                    later.request.run_id
                ]
                .map(|run_id| run_id.as_u128()),
                [1, 4, 5],
                "{}: later claims follow priority",
                test_case.description
            );
            assert_eq!(
                holders(store).await,
                BTreeMap::from([
                    ("customers".to_owned(), 4),
                    ("orders".to_owned(), 2),
                    ("products".to_owned(), 3)
                ]),
                "{}: each run takes the free nodes it writes",
                test_case.description
            );
            assert_eq!(
                waiters(store).await,
                BTreeMap::from([
                    ("customers".to_owned(), vec![5]),
                    ("orders".to_owned(), vec![1, 4])
                ]),
                "{}: runs wait for held nodes in claim order, not priority",
                test_case.description
            );
            let orders = [&first, &other]
                .into_iter()
                .find(|claim| claim.request.run_id == Uuid::from_u128(2))
                .expect("orders owner");
            lose(store, &lease, orders).await;
            assert_eq!(
                holders(store).await["orders"],
                1,
                "{}: a released node passes to its earliest waiter",
                test_case.description
            );
            lose(store, &lease, &waiting).await;
            lose(store, &lease, &overlapping).await;
            assert_eq!(
                (holders(store).await, waiters(store).await.len()),
                (
                    BTreeMap::from([("customers".to_owned(), 5), ("products".to_owned(), 3)]),
                    0
                ),
                "{}: ended runs release their nodes and waits",
                test_case.description
            );
            assert_eq!(
                (
                    event_count(store, RUN_CLAIMED_EVENT).await,
                    event_count(store, RUN_TERMINATED_EVENT).await,
                    runs_in(store, "failed").await.len(),
                ),
                (
                    test_case.expected_claim_events,
                    test_case.expected_failed_runs,
                    test_case.expected_failed_runs
                ),
                "{}",
                test_case.description
            );
            close_store(second).await;
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_more_than_one_page_of_runs_writing_a_held_node_when_claiming_then_each_waits_in_claim_order_without_more_work_per_claim()
 {
    let test_cases = [
        BacklogClaimTestCase {
            description: "SQLite admits more than a page of waiters in claim order",
            backend: Backend::Sqlite,
            expected_independent_run: 105,
        },
        BacklogClaimTestCase {
            description: "PostgreSQL admits more than a page of waiters in claim order",
            backend: Backend::Postgres,
            expected_independent_run: 105,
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
            let elected = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            let lease = hold_lease(store, elected).await;
            let limits = BTreeMap::new();
            queue_fake(store, &[fake_request(scope, 1, 0, &["orders"])]).await;
            claim_next_run::<FakeHost>(store, &lease, &limits, None)
                .await
                .expect("claim the holder")
                .expect("available");
            let mut backlog: Vec<_> = (2..=104)
                .map(|id| fake_request(scope, id, 0, &["orders"]))
                .collect();
            backlog.push(fake_request(scope, 105, -1, &["customers"]));
            queue_fake(store, &backlog).await;
            let mut claimed = Vec::new();
            let mut statements = Vec::new();
            for _ in 2..=105 {
                let (claim, issued) = STATEMENTS
                    .scope(Cell::new(0), async {
                        let claim = claim_next_run::<FakeHost>(store, &lease, &limits, None).await;
                        (claim, STATEMENTS.with(Cell::get))
                    })
                    .await;
                claimed.push(
                    claim
                        .expect("claim")
                        .expect("every queued run is admitted")
                        .request
                        .run_id
                        .as_u128(),
                );
                statements.push(issued);
            }
            assert_eq!(
                claimed,
                (2..=105).collect::<Vec<u128>>(),
                "{}: runs are admitted in queue order",
                test_case.description
            );
            assert_eq!(
                (waiters(store).await, holders(store).await),
                (
                    BTreeMap::from([("orders".to_owned(), (2..=104).collect::<Vec<u128>>())]),
                    BTreeMap::from([
                        ("customers".to_owned(), test_case.expected_independent_run),
                        ("orders".to_owned(), 1)
                    ])
                ),
                "{}",
                test_case.description
            );
            assert!(
                statements.iter().all(|issued| *issued <= statements[0]),
                "{}: a claim issues no more statements as waiters pile up: {statements:?}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
