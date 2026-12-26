//! A run retention deletes is lost unless a delivery report shows the target's store held it, and each target's lost runs are counted while its location is active.

use chrono::{DateTime, TimeDelta, Utc};
use dagnet_server::recall_delivery::main::lost_runs::lost_runs;
use dagnet_server::recall_delivery::main::recall_losses::recall_losses;
use dagnet_server::recall_delivery::models::{ExpiredRun, RecallLoss};
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::TransactionMode;
use serde_json::json;
use uuid::Uuid;

use crate::recall_delivery::backlogs_helpers::{
    SentReport, add_location, delivery, record_lost, send_reports,
};
use crate::recall_delivery::test_types::SeededStoreTestCase;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;

const BACKENDS: [SeededStoreTestCase; 2] = [
    SeededStoreTestCase {
        description: "SQLite",
        backend: Backend::Sqlite,
    },
    SeededStoreTestCase {
        description: "PostgreSQL",
        backend: Backend::Postgres,
    },
];

#[test]
fn given_expired_runs_when_lost_runs_are_found_then_only_runs_no_report_shows_held_are_lost() {
    for test_case in BACKENDS {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let east = add_location(store, ("east", false)).await;
            let kept = TimeDelta::days(30);
            let ended_at: DateTime<Utc> = Utc::now() - kept - TimeDelta::hours(1);
            let minutes_after_end =
                |minutes: i64| (kept + TimeDelta::hours(1)).num_minutes() - minutes;
            let listed = |missing, oldest: Option<DateTime<Utc>>, error: Option<&str>| {
                let mut health = delivery(missing, oldest, error);
                health["run_log_days"] = json!(30);
                health
            };
            send_reports(
                store,
                &[
                    SentReport {
                        location_id: east,
                        target: "held",
                        minutes_ago: 5,
                        health: listed(0, None, None),
                    },
                    SentReport {
                        location_id: east,
                        target: "behind",
                        minutes_ago: 5,
                        health: listed(1, Some(ended_at - TimeDelta::hours(1)), None),
                    },
                    SentReport {
                        location_id: east,
                        target: "recent",
                        minutes_ago: minutes_after_end(30),
                        health: listed(0, None, None),
                    },
                    SentReport {
                        location_id: east,
                        target: "recent",
                        minutes_ago: 5,
                        health: listed(
                            1,
                            Some(ended_at - TimeDelta::hours(1)),
                            Some("the store did not answer"),
                        ),
                    },
                ],
            )
            .await;
            let expired: Vec<ExpiredRun> = ["held", "none", "behind", "recent"]
                .into_iter()
                .map(|target| ExpiredRun {
                    location_id: east,
                    target: target.to_owned(),
                    run_id: Uuid::now_v7(),
                    job_key: "orders".to_owned(),
                    ended_at,
                })
                .collect();
            let transaction = begin(store, TransactionMode::Read).await.expect("begin");
            let (transaction, lost) = lost_runs(transaction, &expired, kept)
                .await
                .expect("lost runs");
            commit(transaction).await.expect("commit");
            let lost: Vec<&str> = lost.iter().map(|run| run.target.as_str()).collect();
            assert_eq!(lost, ["none", "behind"], "{}", test_case.description);
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_lost_run_events_when_losses_are_read_then_each_active_targets_runs_are_counted() {
    for test_case in BACKENDS {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let east = add_location(store, ("east", false)).await;
            let west = add_location(store, ("west", true)).await;
            let base: DateTime<Utc> =
                DateTime::from_timestamp(Utc::now().timestamp(), 0).expect("whole second");
            let earlier = base - TimeDelta::days(31);
            let later = base - TimeDelta::days(30);
            record_lost(store, (east, "dev"), later).await;
            record_lost(store, (east, "dev"), earlier).await;
            record_lost(store, (east, "prod"), earlier).await;
            record_lost(store, (west, "dev"), later).await;
            let transaction = begin(store, TransactionMode::Read).await.expect("begin");
            let (transaction, losses) = recall_losses(transaction).await.expect("losses");
            commit(transaction).await.expect("commit");
            let shown: Vec<(Uuid, String, u64, DateTime<Utc>)> = losses
                .into_iter()
                .map(|loss: RecallLoss| {
                    (
                        loss.location_id,
                        loss.target,
                        loss.runs,
                        loss.latest_ended_at,
                    )
                })
                .collect();
            assert_eq!(
                shown,
                [
                    (east, "dev".to_owned(), 2, later),
                    (east, "prod".to_owned(), 1, earlier),
                ],
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
