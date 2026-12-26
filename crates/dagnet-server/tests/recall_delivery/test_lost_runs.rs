//! A run retention deletes is lost unless a delivery report shows the target's store held it, and each target's lost runs are counted while its location is active.

use crate::recall_delivery::helpers::{seeded_losses, seeded_lost_runs};
use crate::recall_delivery::test_types::{LostRunsTestCase, RecallLossesTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;

#[test]
fn given_expired_runs_when_lost_runs_are_found_then_only_runs_no_report_shows_held_are_lost() {
    let test_cases = [
        LostRunsTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_lost: &["none", "behind"],
        },
        LostRunsTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_lost: &["none", "behind"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            migrate_store(&fixture.store).await.expect("migrate");
            let lost: Vec<String> = seeded_lost_runs(&fixture.store).await;
            assert_eq!(lost, test_case.expected_lost, "{}", test_case.description);
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_lost_run_events_when_losses_are_read_then_each_active_targets_runs_are_counted() {
    let test_cases = [
        RecallLossesTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_losses: &[("dev", 2, 30), ("prod", 1, 31)],
        },
        RecallLossesTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_losses: &[("dev", 2, 30), ("prod", 1, 31)],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            migrate_store(&fixture.store).await.expect("migrate");
            let losses: Vec<(String, u64, i64)> = seeded_losses(&fixture.store).await;
            let losses: Vec<(&str, u64, i64)> = losses
                .iter()
                .map(|(target, runs, days)| (target.as_str(), *runs, *days))
                .collect();
            assert_eq!(
                losses, test_case.expected_losses,
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
