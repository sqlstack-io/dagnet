use crate::helpers::{owner, request};
use crate::store_helpers::{close_test_store, migrate_store, open_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::test_types::PreferenceTestCase;
use dagnet_auth::credentials::main::identities::create_principal::create_principal;
use dagnet_control::preferences::main::read_person_preferences::read_person_preferences;
use reqwest::{Method, StatusCode};
use serde_json::json;

#[test]
fn given_a_person_when_they_set_a_preference_then_only_their_row_changes_across_replicas() {
    let test_cases = [
        PreferenceTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_default: false,
        },
        PreferenceTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_default: false,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let replica = open_store(&fixture.address)
                .await
                .expect("second connection");
            let person = create_principal(store, &owner(), "orders")
                .await
                .expect("person");
            let other = create_principal(store, &owner(), "products")
                .await
                .expect("other");
            for value in [true, false] {
                let (status, body) = request(
                    store,
                    person,
                    (
                        Method::PUT,
                        "/api/control/preferences/job_graph_folders",
                        &json!({"value":value}),
                    ),
                )
                .await;
                assert_eq!(
                    (status, body),
                    (StatusCode::OK, json!({"applied":true})),
                    "{}",
                    test_case.description
                );
                assert_eq!(
                    read_person_preferences(&replica, person)
                        .await
                        .expect("preferences")
                        .job_graph_folders,
                    value
                );
                assert_eq!(
                    read_person_preferences(&replica, other)
                        .await
                        .expect("preferences")
                        .job_graph_folders,
                    test_case.expected_default
                );
            }
            drop(replica);
            close_test_store(fixture).await;
        });
    }
}
