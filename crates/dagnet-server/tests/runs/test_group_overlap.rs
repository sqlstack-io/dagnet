//! A second run of a group that waits while another run of its job runs starts none of its members until the first ends.

use crate::runs::groups_helpers::overlapping_groups;
use crate::runs::test_types::GroupOverlapTestCase;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;

#[test]
fn given_a_running_group_when_another_run_of_it_is_requested_then_it_waits_and_none_of_its_members_start_until_the_first_ends()
 {
    let test_cases = [
        GroupOverlapTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_waiting: true,
            expected_order: vec![0, 0, 0, 1, 1, 1],
            expected_statuses: ("success", "success"),
        },
        GroupOverlapTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_waiting: true,
            expected_order: vec![0, 0, 0, 1, 1, 1],
            expected_statuses: ("success", "success"),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (waiting, order, (first, second)) = overlapping_groups(&fixture.store).await;
            assert_eq!(
                (waiting, order, (first.as_str(), second.as_str())),
                (
                    test_case.expected_waiting,
                    test_case.expected_order,
                    test_case.expected_statuses
                ),
                "{}: the second run waits on the first, then runs its members after the first's",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
