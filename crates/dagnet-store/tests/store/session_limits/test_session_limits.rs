//! PostgreSQL holds every server session to a statement and an idle-in-transaction limit, and a session it cuts off is reported.

use crate::session_limits::helpers::{cut_off_session, session_limits};
use crate::session_limits::test_types::{CancelledBeginTestCase, PoolTestCase};
use crate::session_limits::test_types::{CutOffReport, CutOffTestCase, SessionLimitTestCase};
use crate::store_helpers::HOST;
use crate::store_helpers::run;
use dagnet_store::causes::models::ControlCauseCase;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::models::PostgresStore;
use dagnet_store::store::models::TransactionMode;
use dagnet_store::store::{
    main::{
        available_connections::available_connections, open_postgres_store::open_postgres_store,
    },
    models::ControlStore,
};
use futures_util::FutureExt;

#[test]
fn given_a_cancelled_begin_when_the_session_is_reused_then_the_next_read_has_its_own_snapshot() {
    let test_cases = [CancelledBeginTestCase {
        description: "a direct heartbeat between cancellation and a read",
        expected_snapshot: ("repeatable read", "on"),
    }];
    for test_case in test_cases {
        run(async {
            let Ok(url) = std::env::var("DAGNET_TEST_CONTROL_POSTGRES_URL") else {
                return;
            };
            let pool = sqlx_postgres::PgPoolOptions::new()
                .max_connections(1)
                .test_before_acquire(false)
                .connect(&url)
                .await
                .expect("open");
            let store = ControlStore::Postgres(PostgresStore {
                pool: pool.clone(),
                host: HOST,
            });
            // Skip the checkout ping so the first poll sends BEGIN and waits for its reply.
            assert!(
                begin(&store, TransactionMode::Read)
                    .now_or_never()
                    .is_none()
            );
            // A heartbeat runs directly on the pool before opening a read snapshot.
            sqlx_core::query::query("SELECT statement_timestamp()")
                .execute(&pool)
                .await
                .expect("heartbeat");
            let read = begin(&store, TransactionMode::Read)
                .await
                .expect("fresh snapshot");
            let (read, rows) = dagnet_store::store::main::query::query(
                read,
                "SELECT current_setting('transaction_isolation') AS isolation, \
                 current_setting('transaction_read_only') AS read_only",
                Vec::new(),
            )
            .await
            .expect("snapshot settings");
            assert_eq!(
                (
                    rows[0]["isolation"].as_str().expect("isolation"),
                    rows[0]["read_only"].as_str().expect("read-only mode")
                ),
                test_case.expected_snapshot,
                "{}",
                test_case.description
            );
            drop(read);
            pool.close().await;
        });
    }
}

#[test]
fn given_a_pool_size_when_postgres_opens_then_the_pool_honors_the_limit_and_reports_reserved_slots()
{
    let test_cases = [
        PoolTestCase {
            description: "small pool",
            expected_size: 3,
        },
        PoolTestCase {
            description: "single connection",
            expected_size: 1,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Ok(url) = std::env::var("DAGNET_TEST_CONTROL_POSTGRES_URL") else {
                return;
            };
            let ControlStore::Postgres(store) =
                open_postgres_store(&url, (test_case.expected_size, HOST))
                    .await
                    .expect("open")
            else {
                panic!("PostgreSQL required")
            };
            assert_eq!(
                store.pool.options().get_max_connections(),
                test_case.expected_size,
                "{}",
                test_case.description
            );
            let (maximum,reserved):(i64,i64)=sqlx_core::query_as::query_as("SELECT MAX(setting::bigint) FILTER (WHERE name='max_connections'), SUM(setting::int) FILTER (WHERE name!='max_connections') FROM pg_settings WHERE name IN ('max_connections','superuser_reserved_connections','reserved_connections')").fetch_one(&store.pool).await.expect("settings");
            let (total, available) = available_connections(&url).await.expect("probe");
            assert_eq!(
                (i64::from(total), i64::from(available)),
                (maximum, maximum - reserved)
            );
            store.pool.close().await;
        });
    }
}

#[test]
fn given_a_pooled_session_when_a_transaction_begins_then_postgres_holds_it_to_the_server_limits() {
    let test_cases = [
        SessionLimitTestCase {
            description: "a read keeps the session limits",
            mode: TransactionMode::Read,
            expected_limits: ("5min", "2min"),
        },
        SessionLimitTestCase {
            description: "a write keeps the session limits",
            mode: TransactionMode::Write,
            expected_limits: ("5min", "2min"),
        },
        SessionLimitTestCase {
            description: "a migration gets the long limits",
            mode: TransactionMode::Migrate,
            expected_limits: ("30min", "30min"),
        },
    ];
    for test_case in test_cases {
        let Some((statement, idle)) = run(session_limits(test_case.mode)) else {
            continue;
        };
        assert_eq!(
            (statement.as_str(), idle.as_str()),
            test_case.expected_limits,
            "{}",
            test_case.description
        );
    }
}

#[test]
fn given_a_session_past_its_limit_when_postgres_cuts_it_off_then_the_store_records_the_cause() {
    let test_cases = [
        // PostgreSQL sends an idle cut-off's FATAL and closes; the next query draws a reset, and
        // Windows drops received data on a reset, so its client sees only the reset.
        #[cfg(not(windows))]
        CutOffTestCase {
            description: "a transaction left idle past its limit",
            session: (
                TransactionMode::Read,
                "SET LOCAL idle_in_transaction_session_timeout = 300",
                1500,
                "SELECT 1 AS one",
            ),
            expected_report: CutOffReport {
                cause: Some(ControlCauseCase::SessionCutOff),
                events: vec![true],
            },
        },
        CutOffTestCase {
            description: "a write statement that ran past its limit",
            session: (
                TransactionMode::Write,
                "SET LOCAL statement_timeout = 300",
                0,
                "SELECT pg_sleep(3)",
            ),
            expected_report: CutOffReport {
                cause: Some(ControlCauseCase::SessionCutOff),
                events: vec![false],
            },
        },
        // A slow read, such as a page's list of a large run's statements, fails on its own: the
        // database answered, so the control database stays healthy and no outage is recorded.
        CutOffTestCase {
            description: "a read statement that ran past its limit",
            session: (
                TransactionMode::Read,
                "SET LOCAL statement_timeout = 300",
                0,
                "SELECT pg_sleep(3)",
            ),
            expected_report: CutOffReport {
                cause: Some(ControlCauseCase::SessionCutOff),
                events: vec![],
            },
        },
    ];
    for test_case in test_cases {
        let Some(observed) = run(cut_off_session(test_case.session)) else {
            continue;
        };
        assert_eq!(
            observed, test_case.expected_report,
            "{}",
            test_case.description
        );
    }
}
