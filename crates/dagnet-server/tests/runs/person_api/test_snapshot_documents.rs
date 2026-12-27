//! A person who may view every current node reads a target-level document of the current snapshot whole, revalidating by its ETag; anyone else is refused, and a kind the host does not serve at target level is never read.

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use dagnet_auth::access::models::RoleKey;
use dagnet_server::api::models::DefaultRole;
use serde_json::json;

use crate::discovered_sets::helpers::{ITEM_NODES, TARGET, discovered_target, reader};
use crate::runs::person_api::helpers::{masked_refusal, respond};
use crate::runs::person_api::test_types::SnapshotDocumentTestCase;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;

#[test]
fn given_a_published_document_when_a_person_reads_it_by_kind_then_only_a_reader_of_every_node_gets_it()
 {
    let discovered = json!({
        "regions": {"status": "ok", "result": {"tags": {}, "items": [
            {"id": "eu", "depends_on": [], "args": {"region": "eu"}},
            {"id": "us", "depends_on": [], "args": {"region": "us"}}]}},
        "warehouses": {"status": "ok", "result": {"tags": {}, "items": [
            {"id": "north", "depends_on": [], "args": {"warehouse": "north"}}]}},
    });
    let refused = json!({"error": "<refusal>", "decision_id": "<decision>"});
    let test_cases = [
        SnapshotDocumentTestCase {
            description: "a reader of every node gets the whole document",
            reader: "every_node_reader",
            viewed_nodes: &ITEM_NODES,
            kind: "discovered",
            if_none_match: "\"0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d6e\"",
            expected_status: 200,
            answers: true,
            expected_body: discovered,
        },
        SnapshotDocumentTestCase {
            description: "the snapshot's ETag sent back reads as unchanged",
            reader: "revalidating_reader",
            viewed_nodes: &ITEM_NODES,
            kind: "discovered",
            if_none_match: "{etag}",
            expected_status: 304,
            answers: true,
            expected_body: serde_json::Value::Null,
        },
        SnapshotDocumentTestCase {
            description: "a reader of some nodes is refused",
            reader: "one_node_reader",
            viewed_nodes: &["asset:load_orders[eu]"],
            kind: "discovered",
            if_none_match: "\"0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d6e\"",
            expected_status: 403,
            answers: false,
            expected_body: refused,
        },
        SnapshotDocumentTestCase {
            description: "a published kind the host does not serve at target level is not found",
            reader: "other_kind_reader",
            viewed_nodes: &ITEM_NODES,
            kind: "discovered_assets",
            if_none_match: "\"0190f2d4-5c6a-7b8c-9d0e-1f2a3b4c5d6e\"",
            expected_status: 404,
            answers: false,
            expected_body: json!({"error": "snapshot document"}),
        },
    ];
    for backend in [Backend::Sqlite, Backend::Postgres] {
        run(async {
            let Some(test_store) = open_test_store(backend).await else {
                return;
            };
            let store = &test_store.store;
            migrate_store(store).await.expect("migrate");
            let (context, administrator, location_id) = discovered_target(store).await;
            let base =
                format!("/api/control/locations/{location_id}/targets/{TARGET}/snapshot-documents");
            let every_node = reader(
                store,
                (&context, administrator, location_id),
                (
                    "etag_reader",
                    ("etag_role", &ITEM_NODES),
                    RoleKey::Custom("etag_role".into()),
                ),
            )
            .await;
            let first = respond(
                store,
                (every_node, DefaultRole::None),
                Request::get(format!("{base}/discovered"))
                    .body(Body::empty())
                    .expect("request"),
            )
            .await;
            let etag = first.headers().get(header::ETAG).cloned().expect("an ETag");
            let snapshot_id = etag.to_str().expect("text").trim_matches('"');
            assert!(
                uuid::Uuid::parse_str(snapshot_id).is_ok(),
                "the ETag is the snapshot id"
            );
            for test_case in &test_cases {
                let person = reader(
                    store,
                    (&context, administrator, location_id),
                    (
                        test_case.reader,
                        (test_case.reader, test_case.viewed_nodes),
                        RoleKey::Custom(test_case.reader.into()),
                    ),
                )
                .await;
                let held = test_case
                    .if_none_match
                    .replace("{etag}", etag.to_str().expect("text"));
                let request = Request::get(format!("{base}/{}", test_case.kind))
                    .header(header::IF_NONE_MATCH, held)
                    .body(Body::empty())
                    .expect("request");
                let response = respond(store, (person, DefaultRole::None), request).await;
                let status = response.status().as_u16();
                let returned_etag = response.headers().get(header::ETAG).cloned();
                let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
                let body = masked_refusal(
                    serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null),
                );
                assert_eq!(
                    (status, body),
                    (test_case.expected_status, test_case.expected_body.clone()),
                    "{backend:?}: {}",
                    test_case.description
                );
                assert_eq!(
                    returned_etag,
                    test_case.answers.then(|| etag.clone()),
                    "{}",
                    test_case.description
                );
            }
            close_test_store(test_store).await;
        });
    }
}
