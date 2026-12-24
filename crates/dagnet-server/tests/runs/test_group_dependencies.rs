//! A member whose upstream member failed runs or ends skipped as its group's dependency policy for it says.

use crate::runs::groups_helpers::dependents_after_a_failure;
use crate::runs::test_types::GroupDependencyTestCase;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use serde_json::json;

#[test]
fn given_a_failed_member_when_its_dependents_react_then_each_dependency_policy_and_override_applies()
 {
    let test_cases = [
        GroupDependencyTestCase {
            description: "SQLite: partial by default runs both dependents",
            backend: Backend::Sqlite,
            dependency_failure: json!({}),
            expected_marts: "claimed",
            expected_inventory: "claimed",
        },
        GroupDependencyTestCase {
            description: "SQLite: skip ends dependents without running them",
            backend: Backend::Sqlite,
            dependency_failure: json!({"marts_job": "skip", "inventory_job": "skip"}),
            expected_marts: "skipped",
            expected_inventory: "skipped",
        },
        GroupDependencyTestCase {
            description: "SQLite: run builds every dependent regardless",
            backend: Backend::Sqlite,
            dependency_failure: json!({"marts_job": "run", "inventory_job": "run"}),
            expected_marts: "claimed",
            expected_inventory: "claimed",
        },
        GroupDependencyTestCase {
            description: "SQLite: a member override differs from the group default",
            backend: Backend::Sqlite,
            dependency_failure: json!({"inventory_job": "skip"}),
            expected_marts: "claimed",
            expected_inventory: "skipped",
        },
        GroupDependencyTestCase {
            description: "PostgreSQL: partial by default runs both dependents",
            backend: Backend::Postgres,
            dependency_failure: json!({}),
            expected_marts: "claimed",
            expected_inventory: "claimed",
        },
        GroupDependencyTestCase {
            description: "PostgreSQL: skip ends dependents without running them",
            backend: Backend::Postgres,
            dependency_failure: json!({"marts_job": "skip", "inventory_job": "skip"}),
            expected_marts: "skipped",
            expected_inventory: "skipped",
        },
        GroupDependencyTestCase {
            description: "PostgreSQL: run builds every dependent regardless",
            backend: Backend::Postgres,
            dependency_failure: json!({"marts_job": "run", "inventory_job": "run"}),
            expected_marts: "claimed",
            expected_inventory: "claimed",
        },
        GroupDependencyTestCase {
            description: "PostgreSQL: a member override differs from the group default",
            backend: Backend::Postgres,
            dependency_failure: json!({"inventory_job": "skip"}),
            expected_marts: "claimed",
            expected_inventory: "skipped",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (reactions, group) =
                dependents_after_a_failure(&fixture.store, test_case.dependency_failure.clone())
                    .await;
            assert_eq!(
                (
                    reactions["marts_job"].as_str(),
                    reactions["inventory_job"].as_str(),
                    group.as_str()
                ),
                (
                    test_case.expected_marts,
                    test_case.expected_inventory,
                    "failed"
                ),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
