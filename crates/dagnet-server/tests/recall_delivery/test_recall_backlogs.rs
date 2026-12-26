//! A target is listed while its oldest run waiting for the store ended more than an hour ago or its passes have failed for more than an hour, judged from its own newest reports of the last day.

use crate::recall_delivery::helpers::seeded_backlogs;
use crate::recall_delivery::test_types::{RecallBacklogsTestCase, ShownBacklog};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;

/// Of the seeded targets: `dev` waits two hours, `half` waits three while failing, `ops` fails for three hours, and `prod`'s run waited 20 of its 30 days; `qa` waited ten minutes, `new` failed for half an hour, `fixed` caught up, `stale` reported over a day ago and archived `west` is left out.
const LISTED: &[ShownBacklog] = &[
    ("dev", Some(3), Some(2), false, None, false),
    ("half", Some(4), Some(3), true, Some("refused"), false),
    (
        "ops",
        Some(0),
        None,
        true,
        Some("the store did not answer"),
        false,
    ),
    ("prod", Some(1), Some(20 * 24), false, None, true),
];

#[test]
fn given_targets_reporting_recall_delivery_when_backlogs_are_read_then_only_long_waits_and_long_failures_of_active_locations_are_listed()
 {
    let test_cases = [
        RecallBacklogsTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_backlogs: LISTED,
        },
        RecallBacklogsTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_backlogs: LISTED,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            migrate_store(&fixture.store).await.expect("migrate");
            let shown: Vec<ShownBacklog> = seeded_backlogs(&fixture.store).await;
            assert_eq!(
                shown, test_case.expected_backlogs,
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
