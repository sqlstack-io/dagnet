use crate::authorization::helpers::read_page;
use crate::authorization::test_types::AuditTestCase;
use crate::fault_helpers::{install_fault, remove_fault};
use crate::fault_types::TransactionFault;
use crate::store_helpers::{close_store, close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use chrono::{DateTime, Utc};
use dagnet_auth::credentials::main::audit::append_audit::append_audit;
use dagnet_auth::credentials::main::identities::create_principal::create_principal;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit},
    models::TransactionMode,
};
use serde_json::{Value, json};
use uuid::Uuid;
#[test]
fn given_security_audit_pages_when_clocks_go_back_then_commit_order_and_atomicity_hold() {
    let test_cases = [
        AuditTestCase {
            description: "SQLite durable audit pages",
            backend: Backend::Sqlite,
            expected_page_length: 2,
        },
        AuditTestCase {
            description: "PostgreSQL durable audit pages",
            backend: Backend::Postgres,
            expected_page_length: 2,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let replica = crate::store_helpers::open_store(&fixture.address)
                .await
                .expect("replica");
            let context = AuditContext {
                actor: "local-control-store-owner".into(),
                granting_role: "control-store-owner".into(),
                request_id: Uuid::now_v7(),
                ip_address: Some("127.0.0.1".parse().expect("local peer")),
            };
            let cursor = 0;
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/credentials/fixtures/security_audit_order.json");
            let inputs: Value = serde_json::from_str(
                &std::fs::read_to_string(path).expect("fixture clock fixture"),
            )
            .expect("clock inputs");
            let mut ids = Vec::new();
            for (index, timestamp) in inputs["occurred_at"]
                .as_array()
                .expect("clock steps")
                .iter()
                .enumerate()
            {
                let mut transaction = begin(store, TransactionMode::Write)
                    .await
                    .expect("append clock fact");
                transaction.now = timestamp
                    .as_str()
                    .expect("timestamp")
                    .parse::<DateTime<Utc>>()
                    .expect("clock value");
                let id = Uuid::now_v7();
                ids.push(id);
                let transaction = append_audit(
                    transaction,
                    &context,
                    (id, "audit.cursor_fixture"),
                    (
                        json!({"observation":index}),
                        json!(null),
                        json!({"recorded":true}),
                    ),
                )
                .await
                .expect("durable clock fact");
                commit(transaction).await.expect("commit clock fact");
            }
            let first = read_page(&replica, ((cursor, None), 2))
                .await
                .expect("first bounded page");
            assert_eq!(
                first.len(),
                test_case.expected_page_length,
                "{}",
                test_case.description
            );
            assert_eq!(
                first.iter().map(|event| event.event_id).collect::<Vec<_>>(),
                ids[..2]
            );
            assert!(first[0].occurred_at > first[1].occurred_at);
            assert_eq!(first[0].storage_id, cursor + 1);
            assert_eq!(first[1].storage_id, cursor + 2);
            assert_eq!(first[1].actor, context.actor);
            assert_eq!(first[1].granting_role, context.granting_role);
            assert_eq!(first[1].request_id, context.request_id);
            assert_eq!(first[1].ip_address.as_deref(), Some("127.0.0.1"));
            assert_eq!(first[1].scope_json, json!({"observation":1}));
            assert_eq!(first[1].before_json, json!(null));
            assert_eq!(first[1].after_json, json!({"recorded":true}));
            let last = read_page(store, ((first[1].storage_id, None), 2))
                .await
                .expect("strict continuation");
            assert_eq!(
                last.iter().map(|event| event.event_id).collect::<Vec<_>>(),
                ids[2..]
            );
            let newest = read_page(store, ((cursor, Some(last[0].storage_id)), 100))
                .await
                .expect("newest-first window");
            assert_eq!(
                newest
                    .iter()
                    .map(|event| event.event_id)
                    .collect::<Vec<_>>(),
                [ids[1], ids[0]],
                "both bounds are exclusive and the window reads newest first"
            );
            let cursor = last[0].storage_id;
            assert!(
                read_page(store, ((cursor, None), 100))
                    .await
                    .expect("empty continuation")
                    .is_empty()
            );
            for bounds in [((-1, None), 1), ((0, None), 0), ((0, None), 101)] {
                assert!(matches!(
                    read_page(store, bounds).await,
                    Err(ControlError::Invalid(_))
                ));
            }
            let fault = TransactionFault {
                description: "audit append fails atomically",
                table: "dgn_security_audit",
                operation: "INSERT",
                condition: "",
                sqlite_body: "SELECT RAISE(ABORT, 'audit unavailable')",
                postgres_body: "RAISE EXCEPTION 'audit unavailable'",
            };
            install_fault(store, &fault).await;
            assert!(
                create_principal(store, &context, "orders-rollback")
                    .await
                    .is_err()
            );
            remove_fault(store, &fault).await;
            assert!(
                read_page(&replica, ((cursor, None), 100))
                    .await
                    .expect("failed audit did not publish")
                    .is_empty()
            );
            create_principal(store, &context, "orders-rollback")
                .await
                .expect("failed principal did not persist");
            let after = read_page(store, ((cursor, None), 100))
                .await
                .expect("successful retry");
            assert_eq!(after.len(), 1);
            assert_eq!(after[0].storage_id, cursor + 1);
            let cursor = after[0].storage_id;
            let (left, right) = tokio::join!(
                create_principal(store, &context, "orders-concurrent"),
                create_principal(&replica, &context, "customers-concurrent"),
            );
            assert_ne!(
                left.expect("first concurrent append"),
                right.expect("second concurrent append")
            );
            let concurrent = read_page(store, ((cursor, None), 100))
                .await
                .expect("serialized writers");
            assert_eq!(
                concurrent
                    .iter()
                    .map(|event| event.storage_id)
                    .collect::<Vec<_>>(),
                vec![cursor + 1, cursor + 2]
            );
            assert!(
                concurrent
                    .iter()
                    .all(|event| event.action == "principal.created")
            );
            close_store(replica).await;
            close_test_store(fixture).await;
        });
    }
}
