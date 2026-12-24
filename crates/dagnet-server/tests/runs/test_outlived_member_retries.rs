//! Member attempts a person's retries stopped that are still running after every member ended: the group run waits for each of them, and they don't fail the group.

use crate::runs::groups_helpers::group_outlived_by_a_stopped_attempt;
use crate::runs::test_types::OutlivedRetryGroupTestCase;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;

#[test]
fn given_a_stopped_member_attempt_still_running_when_every_member_has_ended_then_the_group_ends_only_after_it()
 {
    let test_cases = [
        OutlivedRetryGroupTestCase {
            description: "SQLite: one retry",
            backend: Backend::Sqlite,
            retries: 1,
            expected_statuses: ("running", "success"),
        },
        OutlivedRetryGroupTestCase {
            description: "SQLite: the retry retried while the first is still stopping, so the group still waits for the second stopped attempt",
            backend: Backend::Sqlite,
            retries: 2,
            expected_statuses: ("running", "running"),
        },
        OutlivedRetryGroupTestCase {
            description: "PostgreSQL: one retry",
            backend: Backend::Postgres,
            retries: 1,
            expected_statuses: ("running", "success"),
        },
        OutlivedRetryGroupTestCase {
            description: "PostgreSQL: the retry retried while the first is still stopping, so the group still waits for the second stopped attempt",
            backend: Backend::Postgres,
            retries: 2,
            expected_statuses: ("running", "running"),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let statuses =
                group_outlived_by_a_stopped_attempt(&fixture.store, test_case.retries).await;
            assert_eq!(
                (statuses.0.as_str(), statuses.1.as_str()),
                test_case.expected_statuses,
                "{}: the group waits for its stopped attempts, which don't fail it",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
