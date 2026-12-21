//! The host replaces effective grants while the same member keeps their assignment.
use crate::authorization::role_helpers::applied_grants;
use crate::authorization::{role_helpers::role_fixture, test_types::CustomRoleTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use serde_json::json;

#[test]
fn given_published_custom_roles_when_republished_then_each_definition_applies_at_once() {
    let test_cases = [
        CustomRoleTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_removed: [false; 3],
        },
        CustomRoleTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_removed: [false; 3],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let roles = role_fixture(store).await;
            for (permissions, nodes, expected) in [
                (json!(["view"]), json!(["orders"]), [true, false, false]),
                (
                    json!(["job.run", "view"]),
                    json!(["orders", "products"]),
                    [true, true, true],
                ),
                (json!(["job.run"]), json!(["orders"]), [false, true, false]),
                (json!(["view"]), json!([]), [false; 3]),
                (json!(["view"]), json!(["orders"]), [true, false, false]),
            ] {
                assert_eq!(
                    applied_grants(store, &roles, (permissions, nodes)).await,
                    expected,
                    "{}",
                    test_case.description
                );
            }
            assert_eq!(
                applied_grants(store, &roles, (json!(null), json!([]))).await,
                test_case.expected_removed
            );
            close_test_store(fixture).await;
        });
    }
}
