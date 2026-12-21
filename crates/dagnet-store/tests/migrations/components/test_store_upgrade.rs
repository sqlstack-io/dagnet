//! Opening a store created before the foreign-key indexes adds them in place and keeps history.

use std::collections::BTreeSet;

use crate::store_helpers::migrate_store;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::test_types::StoreUpgradeTestCase;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::TransactionMode;

const FOREIGN_KEY_INDEXES: [&str; 9] = [
    "dgn_jobs_snapshot",
    "dgn_location_work_session",
    "dgn_location_work_snapshot",
    "dgn_role_assignments_location",
    "dgn_run_requests_run",
    "dgn_runs_rerun_of",
    "dgn_runs_trigger",
    "dgn_triggers_removed",
    "dgn_triggers_snapshot",
];

#[test]
fn given_store_from_previous_schema_when_opening_then_indexes_are_added_and_history_is_kept() {
    let test_cases = [
        StoreUpgradeTestCase {
            description: "SQLite store",
            backend: Backend::Sqlite,
            list_indexes: "SELECT name FROM sqlite_master WHERE type = 'index'",
            expected_indexes: FOREIGN_KEY_INDEXES.to_vec(),
        },
        StoreUpgradeTestCase {
            description: "PostgreSQL store",
            backend: Backend::Postgres,
            list_indexes: "SELECT indexname AS name FROM pg_indexes \
                WHERE schemaname = current_schema()",
            expected_indexes: FOREIGN_KEY_INDEXES.to_vec(),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("create store");
            let mut transaction = begin(store, TransactionMode::Write)
                .await
                .expect("begin downgrade");
            for index in FOREIGN_KEY_INDEXES {
                (transaction, _) = query(transaction, &format!("DROP INDEX {index}"), vec![])
                    .await
                    .expect("drop index to recreate the previous schema");
            }
            let (transaction, before) = query(
                transaction,
                "SELECT installation_id FROM dgn_installation",
                vec![],
            )
            .await
            .expect("read installation before upgrade");
            commit(transaction).await.expect("commit downgrade");

            migrate_store(store)
                .await
                .expect("open store from the previous schema");

            let transaction = begin(store, TransactionMode::Read)
                .await
                .expect("begin read");
            let (transaction, after) = query(
                transaction,
                "SELECT installation_id FROM dgn_installation",
                vec![],
            )
            .await
            .expect("read installation after upgrade");
            let (transaction, indexes) = query(transaction, test_case.list_indexes, vec![])
                .await
                .expect("list indexes");
            commit(transaction).await.expect("finish read");
            let present: BTreeSet<String> = indexes
                .iter()
                .map(|row| row["name"].as_str().expect("index name").to_owned())
                .collect();
            let added: Vec<&str> = test_case
                .expected_indexes
                .iter()
                .copied()
                .filter(|index| present.contains(*index))
                .collect();
            assert_eq!(
                added, test_case.expected_indexes,
                "{}: indexes after upgrade",
                test_case.description
            );
            assert_eq!(
                (before.len(), &before),
                (1, &after),
                "{}: installation history changed",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
