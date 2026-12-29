//! While one writer holds the writer lock, more writers than the pool has connections queue without taking one, so reads, and with them health, still get a connection.

use std::sync::Arc;
use std::time::Duration;

use crate::store_helpers::HOST;
use crate::store_helpers::migrate_store;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::writer_queue::test_types::{
    StepTestCase, WriterBudgetTestCase, WriterCutoffTestCase, WriterQueueTestCase,
    WriterWaitingForLockTestCase,
};
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

#[test]
fn given_a_task_counting_steps_when_it_reads_and_writes_then_both_add_sqlite_work() {
    use dagnet_store::store::main::query::query;
    use dagnet_store::store::testing::STEPS;
    use std::cell::Cell;

    let test_cases = [
        StepTestCase {
            description: "write",
            mode: TransactionMode::Write,
            sql: "CREATE TABLE orders (id INTEGER)",
            expected_rows: 0,
        },
        StepTestCase {
            description: "empty read still executes instructions",
            mode: TransactionMode::Read,
            sql: "SELECT id FROM orders",
            expected_rows: 0,
        },
    ];
    run(STEPS.scope(Cell::new(0), async {
        let fixture = open_test_store(Backend::Sqlite).await.expect("SQLite");
        for test_case in test_cases {
            let tx = begin(&fixture.store, test_case.mode).await.expect("begin");
            let before = STEPS.with(Cell::get);
            let (tx, rows) = query(tx, test_case.sql, vec![]).await.expect("query");
            assert_eq!(
                rows.len(),
                test_case.expected_rows,
                "{}",
                test_case.description
            );
            assert!(STEPS.with(Cell::get) > before, "{}", test_case.description);
            commit(tx).await.expect("commit");
        }
        close_test_store(fixture).await;
    }));
}

#[test]
fn given_writes_around_midnight_when_the_hour_passes_then_the_next_longest_remains_and_only_today_counts()
 {
    use chrono::{TimeDelta, Utc};
    use dagnet_store::store::models::WriterBudget;
    use dagnet_store::store::models::WriterHolder;

    let test_cases = [
        WriterBudgetTestCase {
            description: "both limits inclusive",
            held_ms: 2000,
            statements: 50,
            expected_over: false,
        },
        WriterBudgetTestCase {
            description: "one more statement",
            held_ms: 1,
            statements: 51,
            expected_over: true,
        },
        WriterBudgetTestCase {
            description: "one more millisecond",
            held_ms: 2001,
            statements: 1,
            expected_over: true,
        },
        WriterBudgetTestCase {
            description: "both exceeded count once",
            held_ms: 2001,
            statements: 51,
            expected_over: true,
        },
    ];
    for test_case in test_cases {
        let mut budget = WriterBudget::default();
        let midnight = "2026-01-02T00:00:00Z"
            .parse::<chrono::DateTime<Utc>>()
            .expect("UTC");
        let yesterday = midnight - TimeDelta::minutes(1);
        budget.record(yesterday, Duration::from_secs(3), "earlier", true);
        let held = Duration::from_millis(test_case.held_ms);
        budget.record(
            midnight,
            held,
            "later",
            WriterHolder::over_budget(held, test_case.statements),
        );
        let count = u64::from(test_case.expected_over);
        assert_eq!(
            budget.summary(midnight),
            (
                count,
                Some((yesterday, Duration::from_secs(3), "earlier".into()))
            ),
            "{}",
            test_case.description
        );
        assert_eq!(
            budget.summary(midnight + TimeDelta::minutes(59)),
            (count, Some((midnight, held, "later".into()))),
            "{}",
            test_case.description
        );
        assert_eq!(
            budget.summary(midnight + TimeDelta::hours(1)),
            (u64::from(test_case.expected_over), None),
            "{}",
            test_case.description
        );
    }
}

#[test]
fn given_an_over_budget_writer_when_cut_off_then_only_elapsed_time_is_retryable() {
    use dagnet_store::store::models::WriterHolder;

    let test_cases = [
        WriterCutoffTestCase {
            description: "statement limit",
            held_ms: 1,
            statements: 51,
            expected_retry: false,
        },
        WriterCutoffTestCase {
            description: "time limit",
            held_ms: 2001,
            statements: 1,
            expected_retry: true,
        },
        WriterCutoffTestCase {
            description: "both limits",
            held_ms: 2001,
            statements: 51,
            expected_retry: false,
        },
    ];
    for test_case in test_cases {
        let taken = std::time::Instant::now() - Duration::from_millis(test_case.held_ms);
        let holder = WriterHolder {
            operation: "publish".into(),
            taken,
            locked: taken.into(),
            statements: test_case.statements.into(),
            step: Default::default(),
            group: Default::default(),
            principal: Default::default(),
            activity: Arc::default(),
            log_long_hold: HOST.log_long_hold,
            stop_over_budget: HOST.stop_over_budget,
        };
        let error = holder.check_budget().expect_err(test_case.description);
        assert_eq!(
            error.transient(),
            test_case.expected_retry,
            "{}",
            test_case.description
        );
        assert_eq!(
            dagnet_store::causes::main::control_outage::control_outage(&error),
            test_case.expected_retry,
            "{}",
            test_case.description
        );
    }
}

#[test]
fn given_a_writer_holding_the_lock_when_more_writers_than_connections_wait_then_a_read_still_gets_a_connection()
 {
    let test_cases = [
        WriterQueueTestCase {
            description: "SQLite writers queue in the process",
            backend: Backend::Sqlite,
            waiting_writers: 15,
            expected_outcome: (true, true),
        },
        WriterQueueTestCase {
            description: "PostgreSQL writers queue before taking a connection",
            backend: Backend::Postgres,
            waiting_writers: 15,
            expected_outcome: (true, true),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let holder = begin(store, TransactionMode::Write)
                .await
                .expect("the first writer takes the lock");
            let writers: Vec<tokio::task::JoinHandle<bool>> = (0..test_case.waiting_writers)
                .map(|_| {
                    let store = store.clone();
                    tokio::spawn(async move {
                        let transaction = begin(&store, TransactionMode::Write)
                            .await
                            .expect("a waiting writer gets its turn");
                        commit(transaction).await.is_ok()
                    })
                })
                .collect();
            // Every writer is waiting for the lock before the read asks for a connection.
            tokio::time::sleep(Duration::from_millis(500)).await;
            let read =
                tokio::time::timeout(Duration::from_secs(5), begin(store, TransactionMode::Read))
                    .await;
            let read_served = matches!(read, Ok(Ok(_)));
            drop(read);
            commit(holder).await.expect("the first writer commits");
            let mut writers_committed = true;
            for writer in writers {
                writers_committed &= tokio::time::timeout(Duration::from_secs(30), writer)
                    .await
                    .is_ok_and(|joined| joined.unwrap_or(false));
            }
            assert_eq!(
                (read_served, writers_committed),
                test_case.expected_outcome,
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_another_process_holding_the_database_lock_when_a_writer_waits_for_it_then_the_writer_is_not_reported_holding_it()
 {
    let test_cases = [
        WriterWaitingForLockTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_outcome: (false, true),
        },
        WriterWaitingForLockTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_outcome: (false, true),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let other_process = OtherProcessLock::take(store).await;
            let writer = {
                let store = store.clone();
                tokio::spawn(async move { begin(&store, TransactionMode::Write).await })
            };
            // The writer has its turn and waits inside the database for the other process's lock.
            tokio::time::sleep(Duration::from_millis(500)).await;
            let reported_while_waiting = store.writer_holder().expect("holder").is_some();
            other_process.release().await;
            let transaction = tokio::time::timeout(Duration::from_secs(30), writer)
                .await
                .expect("the writer takes the lock")
                .expect("the writer task")
                .expect("the writer begins");
            let reported_once_locked = store.writer_holder().expect("holder").is_some();
            commit(transaction).await.expect("the writer commits");
            assert_eq!(
                (reported_while_waiting, reported_once_locked),
                test_case.expected_outcome,
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

/// The store's writer lock held on a connection of its own, as another server process holds it.
enum OtherProcessLock {
    Sqlite(rusqlite::Connection),
    Postgres(sqlx_core::pool::PoolConnection<sqlx_postgres::Postgres>),
}

impl OtherProcessLock {
    async fn take(store: &ControlStore) -> Self {
        let (class, object) = HOST.writer_lock;
        match store {
            ControlStore::Sqlite(sqlite) => {
                let connection = rusqlite::Connection::open(&sqlite.path).expect("open");
                connection
                    .execute_batch("BEGIN IMMEDIATE")
                    .expect("take the lock");
                Self::Sqlite(connection)
            }
            ControlStore::Postgres(dagnet_store::store::models::PostgresStore { pool, .. }) => {
                let mut connection = pool.acquire().await.expect("connection");
                sqlx_core::query::query(&format!("SELECT pg_advisory_lock({class}, {object})"))
                    .execute(&mut *connection)
                    .await
                    .expect("take the lock");
                Self::Postgres(connection)
            }
        }
    }

    async fn release(self) {
        let (class, object) = HOST.writer_lock;
        match self {
            Self::Sqlite(connection) => connection.execute_batch("COMMIT").expect("let go"),
            Self::Postgres(mut connection) => {
                sqlx_core::query::query(&format!("SELECT pg_advisory_unlock({class}, {object})"))
                    .execute(&mut *connection)
                    .await
                    .expect("let go");
            }
        }
    }
}
use crate::writer_queue::test_types::WriterSummaryTestCase;
use dagnet_store::{
    store::testing::contended_lines,
    store_notes::{main::within_store_request::within_store_request, models::StoreRequest},
    writer_summary::main::writer_summary::writer_summary,
};
use std::sync::PoisonError;
#[test]
fn given_writers_queued_behind_a_long_hold_when_summarized_then_health_details_and_the_log_show_their_waits_and_the_hold()
 {
    let held = Duration::from_millis(1200);
    let test_cases = [
        WriterSummaryTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            held,
            gave_up_after: Duration::from_millis(300),
            expected_outcome: (1, true, ((1, true), (1, true), (1, true)), true, true),
        },
        WriterSummaryTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            held,
            gave_up_after: Duration::from_millis(300),
            expected_outcome: (1, true, ((1, true), (1, true), (1, true)), true, true),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            // Routes of their own, since PostgreSQL test stores share one database and its writer gate.
            let unique = uuid::Uuid::now_v7().simple();
            let routes = [
                format!("/api/orders/{unique}/hold"),
                format!("/api/orders/{unique}/first"),
                format!("/api/orders/{unique}/second"),
                format!("/api/orders/{unique}/gave-up"),
            ];
            let serving = |route: &str| {
                let timings: Arc<StoreRequest> = Arc::new(StoreRequest::default());
                *timings.route.lock().unwrap_or_else(PoisonError::into_inner) =
                    Some(route.to_owned());
                timings
            };
            let holder =
                within_store_request(serving(&routes[0]), begin(store, TransactionMode::Write))
                    .await
                    .expect("the holding writer takes the lock");
            assert_eq!(
                store
                    .writer_holder()
                    .expect("holder")
                    .map(|(route, _)| route),
                Some(routes[0].clone())
            );
            let waiter = |route: &str| {
                within_store_request(serving(route), async {
                    let transaction = begin(store, TransactionMode::Write)
                        .await
                        .expect("a waiting writer gets its turn");
                    commit(transaction)
                        .await
                        .expect("the waiting writer commits");
                })
            };
            let release = async {
                tokio::time::sleep(test_case.held).await;
                commit(holder).await.expect("the holding writer commits");
            };
            // Its client goes away while it waits, so the request it serves is dropped mid-wait.
            let gives_up = async {
                let waited = tokio::time::timeout(
                    test_case.gave_up_after,
                    within_store_request(serving(&routes[3]), begin(store, TransactionMode::Write)),
                )
                .await;
                drop(waited);
            };
            tokio::join!(waiter(&routes[1]), waiter(&routes[2]), gives_up, release);
            let summary = store
                .writer_activity()
                .expect("activity")
                .and_then(|activity| writer_summary(&activity))
                .expect("writer summary");
            let operation = |route: &str| {
                summary
                    .operations
                    .iter()
                    .find(|operation| operation.operation == route)
                    .cloned()
                    .unwrap_or_else(|| panic!("{route} in {summary:?}"))
            };
            let held_ms = test_case.held.as_millis() as u64;
            let (holding, (first, second), gave_up) = (
                operation(&routes[0]),
                (operation(&routes[1]), operation(&routes[2])),
                operation(&routes[3]),
            );
            let gave_up_ms = test_case.gave_up_after.as_millis() as u64;
            let lines = contended_lines(&summary);
            assert_eq!(
                (
                    holding.turns,
                    holding.hold_ms.max >= held_ms,
                    (
                        (first.turns, first.wait_ms.max >= held_ms - 100),
                        (second.turns, second.wait_ms.max >= held_ms - 100),
                        (gave_up.turns, gave_up.wait_ms.max >= gave_up_ms),
                    ),
                    summary.peak_waiting >= 3,
                    lines
                        .first()
                        .is_some_and(|line| line.starts_with("writer_summary "))
                        && lines[1..]
                            .iter()
                            .all(|line| line.starts_with("writer_summary_operation operation=\"")),
                ),
                test_case.expected_outcome,
                "{}: {summary:?} {lines:?}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
