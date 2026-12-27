//! DagNet's person read routes serve any host's records: mounted with a host other than DagNet's own, they answer with that host's types, refuse a person without a grant, and find no run that isn't there.

use crate::runs::helpers::{TARGET, queued_run};
use crate::runs::person_api::helpers::{masked_refusal, read};
use crate::runs::person_api::test_types::PersonReadTestCase;
use crate::store_helpers::{migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_auth::credentials::main::identities::create_principal::create_principal;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_server::api::models::DefaultRole;
use serde_json::json;
use uuid::Uuid;

#[test]
fn given_the_person_read_routes_mounted_with_another_host_when_a_person_reads_then_the_host_answers_and_access_still_applies()
 {
    let test_cases = [
        PersonReadTestCase {
            description: "follow reads the host section from its own cursor",
            default_role: DefaultRole::Viewer,
            path: "/runs/{run}/follow?events_after=13&notes_after=7",
            expected_status: 200,
            expected_body: json!({"events": [{"run": "{run}", "after": 13, "limit": 1000, "types": []}], "notes": 7, "output": {"state":"not_asked"}}),
        },
        PersonReadTestCase {
            description: "the queue rejects a node filter before listing runs",
            default_role: DefaultRole::Viewer,
            path: "/runs?queued=true&node=orders",
            expected_status: 400,
            expected_body: json!({"error": "the queue is not filtered by node", "code": "invalid_request"}),
        },
        PersonReadTestCase {
            description: "a run listing needs a grant even for an empty result",
            default_role: DefaultRole::None,
            path: "/runs?node=missing",
            expected_status: 403,
            expected_body: json!({"error": "<refusal>", "decision_id": "<decision>"}),
        },
        PersonReadTestCase {
            description: "a check's history is the host's own result type",
            default_role: DefaultRole::Viewer,
            path: "/checks/orders_not_null?limit=7",
            expected_status: 200,
            expected_body: json!([{"check": "orders_not_null", "limit": 7}]),
        },
        PersonReadTestCase {
            description: "a run's events are the host's own event type, read for that run",
            default_role: DefaultRole::Viewer,
            path: "/runs/{run}/events?after=4&limit=2&types=node_finished,%20,%20node_started%20,",
            expected_status: 200,
            expected_body: json!([{"run": "{run}", "after": 4, "limit": 2, "types": ["node_finished", "node_started"]}]),
        },
        PersonReadTestCase {
            description: "a run that isn't there is not found",
            default_role: DefaultRole::Viewer,
            path: "/runs/0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d6e/events",
            expected_status: 404,
            expected_body: json!({"error": "run not found"}),
        },
        PersonReadTestCase {
            description: "a person without a grant is refused before the host reads",
            default_role: DefaultRole::None,
            path: "/checks/orders_not_null",
            expected_status: 403,
            expected_body: json!({"error": "<refusal>", "decision_id": "<decision>"}),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Sqlite).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let (location_id, run_id) = queued_run(store).await;
            let path = format!(
                "/api/control/locations/{location_id}/targets/{TARGET}{}",
                test_case.path.replace("{run}", &run_id.to_string())
            );
            let owner = AuditContext {
                actor: "owner".into(),
                granting_role: "admin".into(),
                request_id: Uuid::now_v7(),
                ip_address: None,
            };
            let person = create_principal(store, &owner, "reader")
                .await
                .expect("person");
            let (status, body) = read(store, (person, test_case.default_role), &path).await;
            let body = masked_refusal(body);
            let expected = serde_json::from_str::<serde_json::Value>(
                &test_case
                    .expected_body
                    .to_string()
                    .replace("{run}", &run_id.to_string()),
            )
            .expect("expected body");
            assert_eq!(
                (status, body),
                (test_case.expected_status, expected),
                "{}",
                test_case.description
            );
        });
    }
}
