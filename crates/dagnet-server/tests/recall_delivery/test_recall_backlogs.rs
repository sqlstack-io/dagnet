//! A target is listed while its oldest run waiting for the store ended more than an hour ago or its passes have failed for more than an hour, judged from its own newest reports of the last day.

use chrono::{DateTime, TimeDelta, Utc};
use dagnet_server::recall_delivery::main::recall_backlogs::recall_backlogs;
use dagnet_server::recall_delivery::models::RecallBacklog;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::TransactionMode;

use crate::recall_delivery::backlogs_helpers::{SentReport, add_location, delivery, send_reports};
use crate::recall_delivery::test_types::RecallBacklogsTestCase;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;

/// What a listed target shows: its target, missing count, oldest waiting run, whether it is failing, its error, whether it is soon pruned, and when.
type Shown = (
    String,
    Option<u64>,
    Option<DateTime<Utc>>,
    bool,
    Option<String>,
    bool,
    Option<DateTime<Utc>>,
);

#[test]
fn given_targets_reporting_recall_delivery_when_backlogs_are_read_then_only_long_waits_and_long_failures_of_active_locations_are_listed()
 {
    let test_cases = [
        RecallBacklogsTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
        },
        RecallBacklogsTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let east = add_location(store, ("east", false)).await;
            let west = add_location(store, ("west", true)).await;
            let now: DateTime<Utc> = Utc::now();
            let base: DateTime<Utc> =
                DateTime::from_timestamp(now.timestamp(), 0).expect("whole second");
            let hours = |hours: i64| base - TimeDelta::hours(hours);
            let report = |location_id, target, minutes_ago, health| SentReport {
                location_id,
                target,
                minutes_ago,
                health,
            };
            send_reports(
                store,
                &[
                    report(east, "dev", 5, delivery(3, Some(hours(2)), None)),
                    report(east, "prod", 5, delivery(1, Some(hours(20 * 24)), None)),
                    report(
                        east,
                        "qa",
                        5,
                        delivery(3, Some(base - TimeDelta::minutes(10)), None),
                    ),
                    report(east, "ops", 180, delivery(0, None, None)),
                    report(
                        east,
                        "ops",
                        5,
                        delivery(0, None, Some("the store did not answer")),
                    ),
                    report(east, "new", 30, delivery(0, None, Some("no store"))),
                    report(east, "new", 5, delivery(0, None, Some("no store"))),
                    report(
                        east,
                        "half",
                        5,
                        delivery(4, Some(hours(3)), Some("refused")),
                    ),
                    report(east, "fixed", 120, delivery(2, Some(hours(5)), None)),
                    report(east, "fixed", 5, delivery(0, None, None)),
                    report(east, "stale", 25 * 60, delivery(2, Some(hours(30)), None)),
                    report(west, "dev", 5, delivery(3, Some(hours(2)), None)),
                ],
            )
            .await;
            let kept = TimeDelta::days(30);
            let transaction = begin(store, TransactionMode::Read).await.expect("begin");
            let (transaction, backlogs) =
                recall_backlogs(transaction, kept).await.expect("backlogs");
            commit(transaction).await.expect("commit");
            let shown: Vec<Shown> = backlogs
                .iter()
                .map(|backlog: &RecallBacklog| {
                    assert_eq!(backlog.location_name, "east", "{}", test_case.description);
                    (
                        backlog.target.clone(),
                        backlog.missing,
                        backlog.oldest_missing_at,
                        backlog.failing_since.is_some(),
                        backlog.error.clone(),
                        backlog.prune_soon,
                        backlog.prunes_at,
                    )
                })
                .collect();
            let expected: Vec<Shown> = vec![
                (
                    "dev".into(),
                    Some(3),
                    Some(hours(2)),
                    false,
                    None,
                    false,
                    Some(hours(2) + kept),
                ),
                (
                    "half".into(),
                    Some(4),
                    Some(hours(3)),
                    true,
                    Some("refused".into()),
                    false,
                    Some(hours(3) + kept),
                ),
                (
                    "ops".into(),
                    Some(0),
                    None,
                    true,
                    Some("the store did not answer".into()),
                    false,
                    None,
                ),
                (
                    "prod".into(),
                    Some(1),
                    Some(hours(20 * 24)),
                    false,
                    None,
                    true,
                    Some(hours(20 * 24) + kept),
                ),
            ];
            assert_eq!(shown, expected, "{}", test_case.description);
            close_test_store(fixture).await;
        });
    }
}
