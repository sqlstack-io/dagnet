use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::test_types::CoreTestCase;
use dagnet_store::migrations::constants::{CORE, DAGNET_SCHEMA};
use dagnet_store::migrations::main::plan_migration::plan_migration;
use dagnet_store::migrations::models::{Component, MigrationPlan};
use dagnet_store::migrations::testing::component_digest;
use dagnet_store::store::main::{begin::begin, commit::commit, query::query};
use dagnet_store::store::models::TransactionMode;

const CHECKSUM: &str = "e33ed21e80a6cf6d4fdfd4ceae758c5a74f2a0c70e2211ce3ae469cd4489e2d3";

#[test]
fn given_a_fresh_store_when_opened_twice_then_only_the_core_component_is_installed() {
    let test_cases = [
        CoreTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            tables: "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            expected_version: 36,
        },
        CoreTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            tables: "SELECT table_name AS name FROM information_schema.tables WHERE table_schema=current_schema() AND table_type='BASE TABLE'",
            expected_version: 36,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            let postgres = matches!(test_case.backend, Backend::Postgres);
            for ending in ["\n", "\r\n"] {
                let checkout = |text: &str| text.replace("\r\n", "\n").replace('\n', ending);
                let component = Component {
                    schema: &checkout(CORE.schema),
                    indexes: &checkout(CORE.indexes),
                    ..CORE
                };
                assert_eq!(component_digest(&component, postgres), CHECKSUM);
            }
            let plan = || plan_migration(store, &DAGNET_SCHEMA);
            assert_eq!(
                plan().await.expect("dry run").components,
                [(
                    "core",
                    MigrationPlan::Create {
                        version: test_case.expected_version
                    }
                )]
            );
            migrate_store(store).await.expect("create");
            migrate_store(store).await.expect("reopen");
            assert_eq!(
                plan().await.expect("current").components,
                [(
                    "core",
                    MigrationPlan::Current {
                        version: test_case.expected_version
                    }
                )]
            );
            let tx = begin(store, TransactionMode::Read).await.expect("read");
            let (tx, rows) = query(tx, test_case.tables, vec![]).await.expect("catalog");
            let (tx, components) = query(
                tx,
                "SELECT component, checksum FROM dgn_schema_components",
                vec![],
            )
            .await
            .expect("components");
            commit(tx).await.expect("finish");
            assert_eq!(
                rows.len(),
                52,
                "{}: 50 core tables and two version tables",
                test_case.description
            );
            assert!(rows.iter().all(|row| {
                row["name"]
                    .as_str()
                    .expect("table name")
                    .starts_with("dgn_")
            }));
            assert_eq!(components.len(), 1);
            assert_eq!(components[0]["component"], "core");
            assert_eq!(components[0]["checksum"], CHECKSUM);
            close_test_store(fixture).await;
        });
    }
}
