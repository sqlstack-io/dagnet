use serde_json::json;
use uuid::Uuid;

use crate::authorization::helpers::{acknowledge_audit, age_audit, audit_rows};
use crate::authorization::location_helpers::create_location;
use crate::authorization::test_types::AuditRetentionTestCase;
use crate::store_helpers::migrate_store;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_auth::credentials::main::audit::append_audit::append_audit;
use dagnet_auth::credentials::main::audit::prune_audit::prune_audit;
use dagnet_auth::credentials::models::{AuditContext, AuditRetention};
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::TransactionMode;

#[test]
fn given_expired_audit_rows_when_pruned_then_undelivered_rows_survive_and_storage_ids_advance() {
    let test_cases = [
        AuditRetentionTestCase {
            description: "SQLite keeps undelivered and newest rows",
            backend: Backend::Sqlite,
            expected_retained: 2,
        },
        AuditRetentionTestCase {
            description: "PostgreSQL keeps undelivered and newest rows",
            backend: Backend::Postgres,
            expected_retained: 2,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let context = AuditContext {
                actor: "orders-operator".into(),
                granting_role: "control-store-owner".into(),
                request_id: Uuid::now_v7(),
                ip_address: None,
            };
            let location_id = create_location(store, "orders", "orders-admin")
                .await
                .expect("location");
            let transaction = begin(store, TransactionMode::Write).await.expect("begin");
            let transaction = append_audit(
                transaction,
                &context,
                (Uuid::now_v7(), "audit.retention_fixture"),
                (
                    json!({"location_id": location_id}),
                    json!(null),
                    json!({"recorded": true}),
                ),
            )
            .await
            .expect("append");
            commit(transaction).await.expect("commit");
            let (rows, _) = audit_rows(store).await;
            let through = rows.last().expect("fixture row").1;
            let undelivered = Uuid::now_v7();
            let newest = Uuid::now_v7();
            for event_id in [undelivered, newest] {
                let transaction = begin(store, TransactionMode::Write).await.expect("begin");
                let transaction = append_audit(
                    transaction,
                    &context,
                    (event_id, "audit.retention_fixture"),
                    (json!({}), json!(null), json!({"recorded": true})),
                )
                .await
                .expect("append");
                commit(transaction).await.expect("commit");
            }
            age_audit(store, 401).await;
            acknowledge_audit(store, "orders-audit-sink", through).await;
            let sinks = ["orders-audit-sink".to_string()];
            assert!(AuditRetention::days(0).is_err());
            assert_eq!(
                prune_audit(store, AuditRetention::days(500).expect("horizon"), &sinks)
                    .await
                    .expect("longer horizon")
                    .0,
                0
            );
            let two_sinks = [sinks[0].clone(), "inventory-audit-sink".to_string()];
            assert_eq!(
                prune_audit(store, AuditRetention::default(), &two_sinks)
                    .await
                    .expect("second sink has received nothing")
                    .0,
                0
            );
            let total = rows.len() + 2;
            let (deleted, retained) = prune_audit(store, AuditRetention::default(), &sinks)
                .await
                .expect("prune");
            assert_eq!(
                retained, test_case.expected_retained,
                "{}",
                test_case.description
            );
            assert_eq!(deleted, total - 2);
            let (remaining, deliveries) = audit_rows(store).await;
            let ids: Vec<Uuid> = remaining.iter().map(|(id, _)| *id).collect();
            assert_eq!(ids, [undelivered, newest]);
            assert_eq!(deliveries, 0, "deliveries of pruned rows go with them");
            let transaction = begin(store, TransactionMode::Write).await.expect("begin");
            let transaction = append_audit(
                transaction,
                &context,
                (Uuid::now_v7(), "audit.retention_fixture"),
                (json!({}), json!(null), json!({"recorded": true})),
            )
            .await
            .expect("append after prune");
            commit(transaction).await.expect("commit");
            let (after, _) = audit_rows(store).await;
            assert_eq!(
                after.last().expect("new row").1,
                remaining.last().expect("newest").1 + 1,
                "storage IDs are never reused"
            );
            assert_eq!(
                prune_audit(store, AuditRetention::default(), &sinks)
                    .await
                    .expect("idempotent"),
                (0, test_case.expected_retained)
            );
            close_test_store(fixture).await;
        });
    }
}
