//! A reader that knows its project only by a path test finds the project's development location, and never makes one.

use crate::authorization::test_types::FindDevelopmentLocationTestCase;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_auth::credentials::main::locations::development_location::development_location;
use dagnet_auth::credentials::main::locations::find_development_location::find_development_location;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::TransactionMode;
use uuid::Uuid;

const PROJECT: &str = "/work/orders";

#[test]
fn given_development_locations_when_found_by_a_path_test_then_only_the_accepted_project_of_the_target_answers()
 {
    let test_cases = [
        FindDevelopmentLocationTestCase {
            description: "a path that resolves to the project's folder",
            target: "dev",
            same_project: |path| path.trim_end_matches('/') == PROJECT,
            expected_found: true,
        },
        FindDevelopmentLocationTestCase {
            description: "a path test no project passes",
            target: "dev",
            same_project: |path| path == "/work/customers",
            expected_found: false,
        },
        FindDevelopmentLocationTestCase {
            description: "the same project on a target it has no location for",
            target: "prod",
            same_project: |path| path == PROJECT,
            expected_found: false,
        },
    ];
    for backend in [Backend::Sqlite, Backend::Postgres] {
        run(async {
            let Some(fixture) = open_test_store(backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let context = AuditContext {
                actor: "orders-dev".into(),
                granting_role: "admin".into(),
                request_id: Uuid::now_v7(),
                ip_address: None,
            };
            let orders = development_location(store, (PROJECT, "orders"), "dev", &context)
                .await
                .expect("orders location");
            let customers =
                development_location(store, ("/work/customers-old", "customers"), "dev", &context)
                    .await
                    .expect("customers location");
            for test_case in &test_cases {
                let found =
                    find_development_location(store, test_case.target, test_case.same_project)
                        .await
                        .expect("find");
                assert_eq!(
                    (found, found == Some(customers)),
                    (test_case.expected_found.then_some(orders), false),
                    "{backend:?}: {}",
                    test_case.description
                );
            }
            let (transaction, rows) = query(
                begin(store, TransactionMode::Read).await.expect("begin"),
                "SELECT COUNT(*) AS n FROM {prefix}development_locations",
                vec![],
            )
            .await
            .expect("count");
            commit(transaction).await.expect("commit");
            assert_eq!(
                rows[0]["n"].as_i64(),
                Some(2),
                "{backend:?}: finding makes no location"
            );
            close_test_store(fixture).await;
        });
    }
}
