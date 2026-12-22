//! The health report names the holder and a request recorder receives wait time separately from statements.
use crate::store_helpers::{
    HOST, close_store, close_test_store, migrate_store, open_test_store, run,
};
use crate::store_test_types::Backend;
use crate::test_types::{RequestRecording, WriterHolderTestCase, WriterWaitTestCase};
use dagnet_server::health::main::health_details::health_details;
use dagnet_server::health::main::within_request::within_request;
use dagnet_server::health::models::RequestTimings;
use dagnet_server::health::models::ServerHealth;
use dagnet_server::health::models::TimedRequest;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::open_server_store::open_server_store;
use dagnet_store::store::models::{ControlPool, TransactionMode};
use std::sync::{Arc, PoisonError};
use std::time::Duration;
#[test]
fn given_a_writer_serving_a_route_when_it_holds_the_lock_then_the_server_names_that_route_as_the_holder()
 {
    let route = "/api/locations/{location_id}/targets/{target}/metadata";
    let expected_detail = Some(format!("{route} has held the writer lock for 6 s"));
    let test_cases = [
        WriterHolderTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            route,
            expected_outcome: (Some(route.to_owned()), expected_detail.clone(), None, false),
        },
        WriterHolderTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            route,
            expected_outcome: (Some(route.to_owned()), expected_detail.clone(), None, false),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let server =
                open_server_store(&fixture.address, (ControlPool::for_server(None, 0), HOST))
                    .await
                    .expect("server store");
            let store = &server;
            migrate_store(store).await.expect("migrate");
            let timings: Arc<RequestTimings> = Arc::new(RequestTimings::default());
            *timings
                .store
                .route
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(test_case.route.to_owned());
            let holder = within_request(timings, begin(store, TransactionMode::Write))
                .await
                .expect("the writer takes the lock");
            let held: Option<(String, Duration)> = store.writer_holder().expect("holder");
            let health = ServerHealth::new("1.0.0", false);
            let detail = |held_for: u64| {
                health_details(
                    &health,
                    (
                        held.clone()
                            .map(|(operation, _)| (operation, Duration::from_secs(held_for))),
                        None,
                    ),
                )
                .components[0]
                    .writer_hold
                    .clone()
            };
            let (long, short) = (detail(6), detail(1));
            commit(holder).await.expect("the writer commits");
            assert_eq!(
                (
                    held.map(|(operation, _)| operation),
                    long,
                    short,
                    store.writer_holder().expect("holder").is_some(),
                ),
                test_case.expected_outcome,
                "{}",
                test_case.description
            );
            close_store(server).await;
            close_test_store(fixture).await;
        });
    }
}
#[test]
fn given_a_request_queued_behind_another_writer_when_it_is_slow_then_its_recorder_reports_its_writer_wait()
 {
    let held = Duration::from_millis(400);
    let test_cases = [
        WriterWaitTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            held,
            expected_outcome: (2, true, true, true),
        },
        WriterWaitTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            held,
            expected_outcome: (2, true, true, true),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let server =
                open_server_store(&fixture.address, (ControlPool::for_server(None, 0), HOST))
                    .await
                    .expect("server store");
            let store = &server;
            migrate_store(store).await.expect("migrate");
            let holder = begin(store, TransactionMode::Write)
                .await
                .expect("the other writer takes the lock");
            let timings: Arc<RequestTimings> = Arc::new(RequestTimings::default());
            let (queue, mut received) = tokio::sync::mpsc::channel(1);
            let timed = TimedRequest {
                recording: RequestRecording(queue),
                started: std::time::Instant::now(),
                requested_at: chrono::Utc::now(),
                asked: ("POST".into(), "/api/runs/heartbeat".into(), None),
                timings: Arc::clone(&timings),
                answered: Some((200, Some(0))),
            };
            let request = within_request(timings, async {
                for _ in 0..2 {
                    let transaction = begin(store, TransactionMode::Write)
                        .await
                        .expect("the request gets its turn");
                    commit(transaction).await.expect("the request commits");
                }
            });
            let other_writer = async {
                tokio::time::sleep(test_case.held).await;
                commit(holder).await.expect("the other writer commits");
            };
            tokio::join!(request, other_writer);
            drop(timed);
            let (turns, waited, longest) = received.try_recv().expect("writer timings");
            let held_ms = test_case.held.as_millis() as u64;
            assert_eq!(
                (
                    turns,
                    waited >= held_ms,
                    longest >= held_ms,
                    waited - longest < held_ms,
                ),
                test_case.expected_outcome,
                "{}: {turns} {waited} {longest}",
                test_case.description
            );
            close_store(server).await;
            close_test_store(fixture).await;
        });
    }
}
