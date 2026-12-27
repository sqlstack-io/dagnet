//! A short retention page must not walk the history of unrelated events.

use crate::platform::helpers::seed_events;
use crate::platform::test_types::RetentionPageTestCase;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::platform::constants::EVENT_RETENTION_PAGES;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::Parameter;
use dagnet_store::store::testing::WRITER_TURN;
use std::cell::Cell;

const HISTORY: [(i64, i64); 2] = [(11, 100_010), (100_011, 5_000_010)];

#[test]
fn given_unrelated_sqlite_events_when_retaining_ten_events_then_each_writer_turn_has_bounded_work()
{
    let test_cases = [
        RetentionPageTestCase {
            description: "heartbeats",
            page: EVENT_RETENTION_PAGES.0[0],
            expected_index: "dgn_heartbeat_retention (occurred_at<?)",
        },
        RetentionPageTestCase {
            description: "scheduler events",
            page: EVENT_RETENTION_PAGES.0[1],
            expected_index: "dgn_scheduler_retention (occurred_at<?)",
        },
    ];
    run(async {
        let fixture = open_test_store(Backend::Sqlite)
            .await
            .expect("SQLite store");
        let store = &fixture.store;
        migrate_store(store).await.expect("migrate");
        for (first, last) in HISTORY {
            seed_events(store, first, last).await;
            rusqlite::Connection::open(&fixture.address)
                .expect("open fixture")
                .execute_batch("ANALYZE dgn_lifecycle_event_log")
                .expect("collect statistics");
            for test_case in &test_cases {
                let (plan, deleted, cost) = WRITER_TURN
                    .scope(
                        Cell::default(),
                        write(store, |tx| async move {
                            let params = vec![
                                Parameter::Time(tx.now),
                                Parameter::Integer(EVENT_RETENTION_PAGES.1 as i64),
                            ];
                            let (tx, plan) = query(
                                tx,
                                &format!("EXPLAIN QUERY PLAN {}", test_case.page),
                                params.clone(),
                            )
                            .await?;
                            let (tx, deleted) = query(tx, test_case.page, params).await?;
                            Ok((
                                tx,
                                (
                                    format!("{plan:?}"),
                                    deleted.len(),
                                    WRITER_TURN.with(Cell::get).most.1,
                                ),
                            ))
                        }),
                    )
                    .await
                    .expect("explain retention");
                eprintln!("SQLite {} {last}: {cost} VM steps", test_case.description);
                assert_eq!(deleted, 10, "{}", test_case.description);
                assert!(
                    plan.contains(test_case.expected_index) && !plan.contains("SCAN "),
                    "{}: {plan}",
                    test_case.description
                );
                assert!(
                    (1..1000).contains(&cost),
                    "{}: {cost}",
                    test_case.description
                );
            }
        }
        close_test_store(fixture).await;
    });
}

#[test]
fn given_unrelated_postgres_events_when_retaining_ten_events_then_each_writer_turn_has_bounded_work()
 {
    let test_cases = [
        RetentionPageTestCase {
            description: "heartbeats",
            page: EVENT_RETENTION_PAGES.0[0],
            expected_index: "dgn_heartbeat_retention",
        },
        RetentionPageTestCase {
            description: "scheduler events",
            page: EVENT_RETENTION_PAGES.0[1],
            expected_index: "dgn_scheduler_retention",
        },
    ];
    run(async {
        let Some(fixture) = open_test_store(Backend::Postgres).await else {
            return;
        };
        let store = &fixture.store;
        migrate_store(store).await.expect("migrate");
        let pool = sqlx_postgres::PgPool::connect(&fixture.address)
            .await
            .expect("open fixture");
        for (first, last) in HISTORY {
            seed_events(store, first, last).await;
            sqlx_core::query::query("ANALYZE dgn_lifecycle_event_log")
                .execute(&pool)
                .await
                .expect("collect statistics");
            for test_case in &test_cases {
                let plan = write(store, |tx| async move {
                    let params = vec![
                        Parameter::Time(tx.now),
                        Parameter::Integer(EVENT_RETENTION_PAGES.1 as i64),
                    ];
                    query(
                        tx,
                        &format!("EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON) {}", test_case.page),
                        params,
                    )
                    .await
                })
                .await
                .expect("explain and execute retention");
                let root = &plan[0]["QUERY PLAN"][0]["Plan"];
                let cost = root["Shared Hit Blocks"].as_u64().expect("hits")
                    + root["Shared Read Blocks"].as_u64().expect("reads");
                eprintln!("PostgreSQL {} {last}: {cost} blocks", test_case.description);
                assert_eq!(root["Actual Rows"], 10, "{}", test_case.description);
                let plan = root.to_string();
                assert!(
                    plan.contains(test_case.expected_index)
                        && plan.contains("occurred_at <")
                        && !plan.contains("Seq Scan"),
                    "{}: {plan}",
                    test_case.description
                );
                assert!(
                    (1..128).contains(&cost),
                    "{}: {cost}",
                    test_case.description
                );
            }
        }
        pool.close().await;
        close_test_store(fixture).await;
    });
}
