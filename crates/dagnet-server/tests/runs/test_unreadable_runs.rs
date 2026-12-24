//! A run row whose stored request no release reads is named by a marker in listings and fails alone when the scheduler reaches it, while every other run carries on.

use crate::location_helpers::create_location;
use crate::runs::claims_helpers::{
    fake_request, launched, listed_runs, published_by, published_snapshot, queue_fake, run_numbers,
    stored_status, terminal_reason_code, unaddressable_copy, unclaimed_queued, unreadable_request,
};
use crate::runs::helpers::TARGET;
use crate::runs::test_types::{
    FakeHost, OtherReleaseTestCase, UnaddressableQueuedRunTestCase, UnreadableQueuedRunTestCase,
    UnreadableRunTestCase,
};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_control::scheduler::main::acquire_lease::acquire_lease;
use dagnet_server::runs::main::execution::claim_next_run::claim_next_run;
use dagnet_server::runs::models::RunReasonCode;
use dagnet_server::runs::types::RunsListing;
use std::collections::BTreeMap;
use uuid::Uuid;

#[test]
fn given_one_unreadable_run_row_among_good_ones_when_listed_then_the_good_runs_list_and_a_marker_names_it()
 {
    let test_cases = [
        UnreadableRunTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_newest: (vec![4, 2, 1], vec![3]),
            expected_window_of_two: (vec![4], vec![3]),
            expected_queue: (vec![1, 2, 4], Vec::new()),
            expected_after_marker: vec![2],
            expected_error: "missing field `run_id`",
        },
        UnreadableRunTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_newest: (vec![4, 2, 1], vec![3]),
            expected_window_of_two: (vec![4], vec![3]),
            expected_queue: (vec![1, 2, 4], Vec::new()),
            expected_after_marker: vec![2],
            expected_error: "missing field `run_id`",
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
            let requests: Vec<_> = (1..=4)
                .map(|id| fake_request(scope, id, 1, &["orders"]))
                .collect();
            queue_fake(store, &requests).await;
            unreadable_request(store, 3, "success").await;
            let newest = listed_runs(store, location, RunsListing::Newest(10, None)).await;
            let marker = newest.1[0].clone();
            let after_marker = listed_runs(
                store,
                location,
                RunsListing::Newest(1, Some((marker.queued_at, marker.run_id))),
            )
            .await;
            assert_eq!(
                (
                    run_numbers(&newest),
                    run_numbers(&listed_runs(store, location, RunsListing::Newest(2, None)).await),
                    run_numbers(&listed_runs(store, location, RunsListing::Queue(10)).await),
                    run_numbers(&after_marker).0,
                    marker.error,
                ),
                (
                    test_case.expected_newest,
                    test_case.expected_window_of_two,
                    test_case.expected_queue,
                    test_case.expected_after_marker,
                    test_case.expected_error.to_owned(),
                ),
                "{}: the readable runs list, the marker takes its place in each window, and paging on from it continues past it",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_an_unreadable_queued_run_ahead_of_good_ones_when_the_scheduler_claims_then_it_fails_alone_and_the_rest_are_admitted()
 {
    let test_cases = [
        UnreadableQueuedRunTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_queue: (vec![2, 3], vec![1]),
            expected_claims: vec![Some(2), Some(3), None, None],
            expected_status: ("failed", "run_record_unreadable: missing field `run_id`"),
            expected_reason_code: Some(RunReasonCode::RunRecordUnreadable),
        },
        UnreadableQueuedRunTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_queue: (vec![2, 3], vec![1]),
            expected_claims: vec![Some(2), Some(3), None, None],
            expected_status: ("failed", "run_record_unreadable: missing field `run_id`"),
            expected_reason_code: Some(RunReasonCode::RunRecordUnreadable),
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
            queue_fake(
                store,
                &[
                    fake_request(scope, 1, 3, &["orders"]),
                    fake_request(scope, 2, 2, &["products"]),
                    fake_request(scope, 3, 1, &["customers"]),
                ],
            )
            .await;
            unreadable_request(store, 1, "queued").await;
            let queue = run_numbers(&listed_runs(store, location, RunsListing::Queue(10)).await);
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            let mut claims = Vec::new();
            for _ in 0..4 {
                claims.push(
                    claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), None)
                        .await
                        .expect("claim past the unreadable run")
                        .map(|claim| claim.request.run_id.as_u128()),
                );
            }
            let (status, reason) = stored_status(store, 1).await;
            assert_eq!(
                (
                    queue,
                    claims,
                    (status.as_str(), reason.as_str()),
                    terminal_reason_code(store, 1).await,
                ),
                (
                    test_case.expected_queue,
                    test_case.expected_claims,
                    test_case.expected_status,
                    test_case.expected_reason_code,
                ),
                "{}: the queue names the unreadable run, the scheduler fails it with its decode error and admits the others",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_queued_run_pinned_to_another_release_s_snapshot_when_the_scheduler_claims_then_it_fails_before_launch_and_the_rest_are_admitted()
 {
    let reason =
        "this run's snapshot was published by release 99.0.0 and the server runs release 0";
    let test_cases = [
        OtherReleaseTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_queue: vec![1, 2, 3],
            expected_claims: vec![Some(2), Some(3), None],
            expected_status: ("failed", reason),
            expected_reason_code: Some(RunReasonCode::ReleaseMismatch),
        },
        OtherReleaseTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_queue: vec![1, 2, 3],
            expected_claims: vec![Some(2), Some(3), None],
            expected_status: ("failed", reason),
            expected_reason_code: Some(RunReasonCode::ReleaseMismatch),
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
            let older = create_location(store, "older orders", "tester")
                .await
                .expect("older location");
            let scope = (
                location,
                published_snapshot(store, (location, TARGET)).await,
            );
            let other_release = published_by(store, (older, TARGET), "99.0.0").await;
            queue_fake(
                store,
                &[
                    fake_request((older, other_release), 1, 3, &["orders"]),
                    fake_request(scope, 2, 2, &["products"]),
                    fake_request(scope, 3, 1, &["customers"]),
                ],
            )
            .await;
            let queue = [
                run_numbers(&listed_runs(store, older, RunsListing::Queue(10)).await).0,
                run_numbers(&listed_runs(store, location, RunsListing::Queue(10)).await).0,
            ]
            .concat();
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            let mut claims = Vec::new();
            for _ in 0..3 {
                claims.push(
                    claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), None)
                        .await
                        .expect("claim past the other release's run")
                        .map(|claim| claim.request.run_id.as_u128()),
                );
            }
            let (status, reason) = stored_status(store, 1).await;
            assert_eq!(
                (
                    queue,
                    claims,
                    (status.as_str(), reason.as_str()),
                    terminal_reason_code(store, 1).await,
                    launched(store, 1).await,
                ),
                (
                    test_case.expected_queue,
                    test_case.expected_claims,
                    test_case.expected_status,
                    test_case.expected_reason_code,
                    false,
                ),
                "{}: the scheduler fails the run pinned to another release's snapshot before launch and admits the others",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_queued_row_whose_run_id_cannot_be_read_when_the_scheduler_claims_then_it_is_skipped_and_the_rest_are_admitted()
 {
    // PostgreSQL stores run IDs as UUIDs, so only SQLite can hold a run ID that doesn't parse.
    let test_cases = [UnaddressableQueuedRunTestCase {
        description: "SQLite",
        backend: Backend::Sqlite,
        expected_claims: vec![Some(1), Some(2), Some(3), None],
        expected_queued: vec!["not-a-run-id"],
    }];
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
            queue_fake(
                store,
                &[
                    fake_request(scope, 1, 3, &["orders"]),
                    fake_request(scope, 2, 2, &["products"]),
                    fake_request(scope, 3, 1, &["customers"]),
                ],
            )
            .await;
            unaddressable_copy(store, 1).await;
            let lease = acquire_lease(store, (Uuid::now_v7(), None))
                .await
                .expect("elect")
                .expect("leader");
            let mut claims = Vec::new();
            for _ in 0..4 {
                claims.push(
                    claim_next_run::<FakeHost>(store, &lease, &BTreeMap::new(), None)
                        .await
                        .expect("claim past the unaddressable run")
                        .map(|claim| claim.request.run_id.as_u128()),
                );
            }
            assert_eq!(
                (claims, unclaimed_queued(store).await),
                (
                    test_case.expected_claims,
                    test_case
                        .expected_queued
                        .into_iter()
                        .map(str::to_owned)
                        .collect::<Vec<_>>(),
                ),
                "{}: the scheduler skips the row it can't address, leaves it as it is, and admits the others",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
