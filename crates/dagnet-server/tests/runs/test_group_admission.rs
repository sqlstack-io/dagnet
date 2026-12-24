//! Group members that share a pool slot run one at a time.

use crate::runs::groups_helpers::members_sharing_one_slot;
use crate::runs::test_types::GroupChildLimitTestCase;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use std::collections::BTreeMap;

#[test]
fn given_group_children_sharing_a_limit_of_one_when_claiming_then_they_run_one_at_a_time() {
    let test_cases = [
        GroupChildLimitTestCase {
            description: "SQLite: the members take the warehouse slot in turn",
            backend: Backend::Sqlite,
            expected_claimed_together: 1,
            expected_jobs: vec!["load_customers", "load_inventory"],
        },
        GroupChildLimitTestCase {
            description: "PostgreSQL: the members take the warehouse slot in turn",
            backend: Backend::Postgres,
            expected_claimed_together: 1,
            expected_jobs: vec!["load_customers", "load_inventory"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (together, slots, jobs) = members_sharing_one_slot(&fixture.store).await;
            assert_eq!(
                (
                    together,
                    slots,
                    jobs.iter().map(String::as_str).collect::<Vec<_>>()
                ),
                (
                    test_case.expected_claimed_together,
                    BTreeMap::from([("warehouse".to_owned(), 1)]),
                    test_case.expected_jobs
                ),
                "{}: one member holds the slot, and the other runs once it is free",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
