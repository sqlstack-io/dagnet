//! DagNet's person read routes serve any host's records: mounted with a host other than DagNet's own, they answer with that host's types, refuse a person without a grant, and find no run that isn't there.

use crate::runs::helpers::{TARGET, queued_run};
use crate::runs::person_api::helpers::{masked_refusal, read};
use crate::runs::person_api::test_types::{HeldPageTestCase, PersonReadTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_auth::credentials::main::identities::create_principal::create_principal;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_server::api::models::DefaultRole;
use serde_json::json;
use uuid::Uuid;

#[test]
fn given_a_held_run_page_when_readers_change_then_each_gets_only_their_own_view() {
    use crate::runs::test_types::FakeHost;
    use axum::{Extension, body::Body, http::Request};
    use dagnet_auth::credentials::models::AuthenticatedPerson;
    use dagnet_server::access::models::Action;
    use dagnet_server::api::main::transport::run_listing_routes::run_listing_routes;
    use dagnet_server::api::models::{BrowserNames, ChangeFeed};
    use dagnet_server::changes::types::ChangeMessage;
    use dagnet_store::store::main::{query::query, write::write};
    use dagnet_store::store::models::Parameter;
    use tower::ServiceExt;

    let test_cases = [
        HeldPageTestCase {
            description: "SQLite masks the held selection for a different reader",
            backend: Backend::Sqlite,
            expected_selection: json!([]),
        },
        HeldPageTestCase {
            description: "PostgreSQL masks the held selection for a different reader",
            backend: Backend::Postgres,
            expected_selection: json!([]),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let (location, run_id) = queued_run(store).await;
            let (_, other_run) = crate::runs::helpers::queued_run_at(store, "returns").await;
            // The embedding host grants its anonymous principal view, without evidence.
            let anonymous = (
                dagnet_auth::credentials::constants::ANONYMOUS_PRINCIPAL,
                DefaultRole::Viewer,
            );
            let listing = format!("/api/control/locations/{location}/targets/{TARGET}/runs");
            let (status, allowed) = read(store, anonymous, &listing).await;
            assert_eq!(status, 200, "{allowed}");
            assert_eq!(allowed["runs"].as_array().unwrap().len(), 1);
            assert_eq!(allowed["runs"][0]["request_json"]["selection"], json!([]));
            let (_, page) = read(store, anonymous, &format!("{listing}/page")).await;
            assert_eq!(page["runs"], allowed["runs"]);
            assert_eq!(page["counts"], json!({"active":1,"queued":1,"queue":1}));
            let other = format!(
                "{listing}/page?query=%7B%22filter%22%3A%7B%22ids%22%3A%5B%22{other_run}%22%5D%7D%7D"
            );
            let (_, excluded) = read(store, anonymous, &other).await;
            assert_eq!(excluded["runs"], json!([]));
            assert_eq!(excluded["counts"], json!({"active":0,"queued":0,"queue":1}));
            let owner = AuditContext {
                actor: "owner".into(),
                granting_role: "admin".into(),
                request_id: Uuid::now_v7(),
                ip_address: None,
            };
            let tester = create_principal(store, &owner, "tester")
                .await
                .expect("requester");
            let reader = create_principal(store, &owner, "reader")
                .await
                .expect("reader");
            let (sender, _) = tokio::sync::broadcast::channel::<ChangeMessage>(8);
            let feed = ChangeFeed {
                sender: sender.clone(),
                stopped: tokio::sync::watch::channel(false).1,
                browser: BrowserNames {
                    session_cookie: "session",
                    csrf_cookie: "csrf",
                    csrf_header: "x-csrf",
                    key_prefix: "test_",
                },
            };
            let router = run_listing_routes::<Action, FakeHost>()
                .with_state(store.clone())
                .layer(Extension(feed))
                .layer(Extension(owner));
            let path = format!("/api/control/locations/{location}/targets/{TARGET}/runs/page");
            let get = |person, role| {
                let request = Request::get(&path)
                    .extension(AuthenticatedPerson(person, None))
                    .extension(role)
                    .body(Body::empty())
                    .expect("request");
                let service = router.clone();
                async move {
                    let response = service.oneshot(request).await.expect("response");
                    let status = response.status().as_u16();
                    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
                        .await
                        .expect("body");
                    (
                        status,
                        serde_json::from_slice::<serde_json::Value>(&bytes).expect("json"),
                    )
                }
            };
            let (status, first) = get(tester, DefaultRole::Viewer).await;
            assert_eq!(status, 200, "{first}");
            assert_eq!(
                first["runs"][0]["request_json"]["selection"],
                json!(["orders"])
            );
            write(store, |transaction| async move {
                query(
                    transaction,
                    "UPDATE {prefix}runs SET kind='group', status='failed' WHERE run_id=$1",
                    vec![Parameter::Id(run_id)],
                )
                .await
            })
            .await
            .expect("change before the notification");
            let (status, second) = get(reader, DefaultRole::Viewer).await;
            assert_eq!(status, 200);
            assert_eq!(second["runs"][0]["status"], "queued");
            assert_eq!(
                second["runs"][0]["request_json"]["selection"], test_case.expected_selection,
                "{}",
                test_case.description
            );
            assert_eq!(get(reader, DefaultRole::None).await.0, 403);
            assert_eq!(get(tester, DefaultRole::Viewer).await.1, first);
            sender.send(ChangeMessage::Resync).expect("subscriber");
            let (_, fresh) = get(tester, DefaultRole::Viewer).await;
            assert_eq!(fresh["runs"][0]["status"], "failed");
            assert_eq!(fresh["counts"]["queued"], 0);
            let groups = format!(
                "{path}?query=%7B%22filter%22%3A%7B%22kinds%22%3A%5B%22job_group%22%5D%7D%7D"
            );
            let (_, filtered) = read(store, (tester, DefaultRole::Viewer), &groups).await;
            assert_eq!(filtered, fresh, "{}", test_case.description);
            write(store, |transaction| async move {
                let ended = transaction.now - chrono::TimeDelta::days(100);
                query(
                    transaction,
                    "UPDATE {prefix}runs SET ended_at=$1 WHERE run_id=$2",
                    vec![Parameter::Time(ended), Parameter::Id(run_id)],
                )
                .await
            })
            .await
            .expect("age the run");
            let retention = dagnet_server::platform::models::ControlRetention {
                run_summary_days: 90,
                scheduler_event_days: 30,
                heartbeat_days: 2,
            };
            let removed =
                dagnet_server::platform::main::maintenance::retain_control::retain_control(
                    store,
                    retention,
                    &[],
                )
                .await
                .expect("retain");
            assert_eq!(removed, 1);
            assert_eq!(get(tester, DefaultRole::Viewer).await.1["runs"], json!([]));
            drop(router);
            close_test_store(fixture).await;
        });
    }
}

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
            description: "a failed tab has no queued rows but counts the queued run",
            default_role: DefaultRole::Viewer,
            path: "/runs/page?query=%7B%22tab%22%3A%22failed%22%7D",
            expected_status: 200,
            expected_body: json!({"runs": [], "unreadable": [], "children": {}, "counts": {"active": 1, "queued": 1, "queue": 1}, "next_cursor": null}),
        },
        PersonReadTestCase {
            description: "run pages still check target access before returning counts",
            default_role: DefaultRole::None,
            path: "/runs/page?query=%7B%7D",
            expected_status: 403,
            expected_body: json!({"error": "<refusal>", "decision_id": "<decision>"}),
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
