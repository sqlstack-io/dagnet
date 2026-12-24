//! A group run ends warn when a member warned, and success only when every member succeeded.

use crate::runs::groups_helpers::group_ending_as;
use crate::runs::test_types::GroupWarnTestCase;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::runs::models::{NodeOutcome, RunOutcome};

const SUCCESS: (NodeOutcome, RunOutcome) = (NodeOutcome::Success, RunOutcome::Success);
const WARN: (NodeOutcome, RunOutcome) = (NodeOutcome::Warn, RunOutcome::Warn);

#[test]
fn given_group_members_that_warn_when_the_group_ends_then_it_ends_warn_unless_every_member_succeeded()
 {
    let test_cases = [
        GroupWarnTestCase {
            description: "SQLite: every member succeeds",
            backend: Backend::Sqlite,
            members: [
                ("staging_job", SUCCESS),
                ("marts_job", SUCCESS),
                ("inventory_job", SUCCESS),
            ],
            expected_group: "success",
        },
        GroupWarnTestCase {
            description: "SQLite: the first member warns",
            backend: Backend::Sqlite,
            members: [
                ("staging_job", WARN),
                ("marts_job", SUCCESS),
                ("inventory_job", SUCCESS),
            ],
            expected_group: "warn",
        },
        GroupWarnTestCase {
            description: "SQLite: a later member warns",
            backend: Backend::Sqlite,
            members: [
                ("staging_job", SUCCESS),
                ("marts_job", SUCCESS),
                ("inventory_job", WARN),
            ],
            expected_group: "warn",
        },
        GroupWarnTestCase {
            description: "PostgreSQL: every member succeeds",
            backend: Backend::Postgres,
            members: [
                ("staging_job", SUCCESS),
                ("marts_job", SUCCESS),
                ("inventory_job", SUCCESS),
            ],
            expected_group: "success",
        },
        GroupWarnTestCase {
            description: "PostgreSQL: the first member warns",
            backend: Backend::Postgres,
            members: [
                ("staging_job", WARN),
                ("marts_job", SUCCESS),
                ("inventory_job", SUCCESS),
            ],
            expected_group: "warn",
        },
        GroupWarnTestCase {
            description: "PostgreSQL: a later member warns",
            backend: Backend::Postgres,
            members: [
                ("staging_job", SUCCESS),
                ("marts_job", SUCCESS),
                ("inventory_job", WARN),
            ],
            expected_group: "warn",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let outcomes = test_case.members.into_iter().collect();
            let (ended, group) = group_ending_as(&fixture.store, &outcomes).await;
            assert_eq!(
                (ended, group.as_str()),
                (
                    vec![
                        "inventory_job".to_owned(),
                        "marts_job".to_owned(),
                        "staging_job".to_owned()
                    ],
                    test_case.expected_group
                ),
                "{}: every member runs once and the group ends as its members did",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
