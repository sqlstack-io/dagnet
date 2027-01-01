#[path = "test_types.rs"]
mod test_types;
use crate::results::test_types::ResultTestCase;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_store::results::main::append_result::append_result;
use dagnet_store::results::models::{InputRead, ResultOrigin, ResultReceipt};
use dagnet_store::store::main::{query::query, write::write};
use serde_json::json;
use uuid::Uuid;

#[test]
fn given_a_producer_when_replaying_decisions_then_only_identical_read_sets_are_idempotent() {
    let test_cases = [
        ResultTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_rows: 2,
        },
        ResultTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_rows: 2,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let producer = ResultReceipt {
                execution_id: Uuid::now_v7(),
                run_id: Uuid::now_v7(),
                location_id: Some(Uuid::now_v7()),
                snapshot_id: Some(Uuid::now_v7()),
                target: "local".into(),
                store_hash: "objects".into(),
                snapshot_name: "default".into(),
                node_type: "asset".into(),
                node_name: "orders".into(),
                partition_key: "[]".into(),
                item_key: None,
                requested_version: "orders/one".into(),
                materialized: true,
                committed_at: chrono::Utc::now(),
                digest: "output".into(),
                cache_key: Some("key".into()),
                reason: "first build".into(),
                outcome: ResultOrigin::Built {
                    definition_hash: "def".into(),
                    version_hash: Some("graph".into()),
                    definition_json: json!({}),
                    metadata_json: json!({}),
                },
                inputs: Default::default(),
            };
            assert!(
                write(store, |tx| append_result(tx, &producer))
                    .await
                    .expect("producer")
            );
            let mut hit = ResultReceipt {
                execution_id: Uuid::now_v7(),
                run_id: Uuid::now_v7(),
                snapshot_name: "preview".into(),
                requested_version: "orders/two".into(),
                materialized: false,
                reason: "match".into(),
                outcome: ResultOrigin::Reused {
                    source_execution_id: producer.execution_id,
                },
                ..producer.clone()
            };
            let read = InputRead {
                input_kind: "asset".into(),
                input_name: "customers".into(),
                input_version: Some("customers/one".into()),
                source_run_id: Some(Uuid::now_v7()),
                read_mode: "version".into(),
                digest: Some("input".into()),
                evidence_json: json!({"item":2}),
            };
            hit.inputs.insert("customers".into(), read.clone());
            let mut foreign = hit.clone();
            foreign.location_id = Some(Uuid::now_v7());
            assert!(
                write(store, |tx| append_result(tx, &foreign))
                    .await
                    .is_err()
            );
            assert!(
                write(store, |tx| append_result(tx, &hit))
                    .await
                    .expect("alias")
            );
            assert!(
                !write(store, |tx| append_result(tx, &hit))
                    .await
                    .expect("replay")
            );
            hit.inputs.insert("another".into(), read);
            assert!(write(store, |tx| append_result(tx, &hit)).await.is_err());
            hit.inputs.remove("customers");
            assert!(write(store, |tx| append_result(tx, &hit)).await.is_err());
            hit.inputs.clear();
            assert!(write(store, |tx| append_result(tx, &hit)).await.is_err());
            let rows = write(store, |tx| query(tx,
                "SELECT r.status,r.source_version,c.phase,c.input_count,c.evidence_json,f.definition_hash \
                 FROM dgn_node_results r JOIN dgn_consumption c USING(execution_id) \
                 LEFT JOIN dgn_fingerprints f USING(execution_id) ORDER BY r.status",
                vec![])).await.expect("stored receipts");
            assert_eq!(
                rows.len(),
                test_case.expected_rows,
                "{}",
                test_case.description
            );
            assert_eq!(rows[0]["input_count"], 0);
            assert_eq!(rows[0]["definition_hash"], "def");
            assert!(rows[1]["definition_hash"].is_null());
            assert_eq!(rows[1]["source_version"], "orders/one");
            assert_eq!(rows[1]["phase"], "bound");
            assert_eq!(rows[1]["evidence_json"], json!({"item":2}));
            close_test_store(fixture).await;
        });
    }
}
