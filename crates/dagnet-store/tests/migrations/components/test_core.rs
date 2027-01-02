use crate::migration_helpers::listed_names;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::test_types::CoreTestCase;
use dagnet_store::migrations::constants::{CORE, DAGNET_SCHEMA};
use dagnet_store::migrations::main::migrate::migrate;
use dagnet_store::migrations::main::plan_migration::plan_migration;
use dagnet_store::migrations::models::{Component, MigrationPlan, Schema};
use dagnet_store::migrations::testing::component_digest;
use dagnet_store::store::main::{begin::begin, commit::commit, query::query};
use dagnet_store::store::models::TransactionMode;

const CHECKSUM: &str = "ff14dab4e109f795f48da7d6c53cd62caf26def9c8d066c4c647364b27b98a17";

#[test]
fn given_a_run_before_component_migrations_when_upgraded_then_its_request_survives() {
    let test_cases = [
        CoreTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            catalog_query: "SELECT name FROM pragma_index_list('dgn_location_work') \
                WHERE name='dgn_location_work_expiry' AND partial=0",
            expected_version: 43,
        },
        CoreTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            catalog_query: "SELECT indexrelid::regclass::text AS name FROM pg_index \
                WHERE indrelid='dgn_location_work'::regclass AND indexrelid='dgn_location_work_expiry'::regclass \
                AND indisvalid AND indpred IS NULL",
            expected_version: 43,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            // Restore the pre-component schema before applying all upgrades.
            let old = CORE.schema.split_once("CREATE TABLE {prefix}calendar_requests").expect("renewal tables").0.replace("\r\n", "\n")
                .replace(",\n    publish_location {uuid} REFERENCES {prefix}locations(location_id),\n    publish_target TEXT", "")
                .replace("CREATE INDEX {prefix}service_accounts_publish_location ON {prefix}service_accounts(publish_location);\n", "")
                .replace(",\n    cli_idle_minutes BIGINT CHECK (cli_idle_minutes >= 5)", "")
                .replace("    request_json {json} NOT NULL,\n    authored_json", "    rewrite_history BOOLEAN NOT NULL DEFAULT FALSE,\n    request_json {json} NOT NULL,\n    authored_json")
                .replace("    kind TEXT NOT NULL,\n    text_hash", "    kind TEXT NOT NULL CHECK (kind IN ('source')),\n    text_hash")
                .replace("    kind TEXT NOT NULL,\n    document_hash", "    kind TEXT NOT NULL CHECK (kind IN ('manifest')),\n    document_hash");
            let baseline = Schema {
                components: &[Component {
                    schema: &old,
                    concurrent_indexes: "",
                    migrations: &[],
                    ..CORE
                }],
                ..DAGNET_SCHEMA
            };
            migrate(store, &baseline).await.expect("baseline");
            let mut tx = begin(store, TransactionMode::Write).await.expect("write");
            for sql in [
                "INSERT INTO dgn_locations(location_id,name,created_by,created_at) VALUES ('018f0000-0000-7000-8000-000000000001','orders','admin','2026-01-01T00:00:00Z')",
                "INSERT INTO dgn_snapshots(snapshot_id,location_id,target,generation,git_dirty,environment_hash,dgn_version,manifest_digest,published_at) SELECT '018f0000-0000-7000-8000-000000000002',location_id,'local',1,FALSE,'env','1','digest',created_at FROM dgn_locations",
                "INSERT INTO dgn_runs(run_id,location_id,target,snapshot_id,kind,origin,root_run_id,requested_by,selection_json,request_json,rewrite_history,write_set_digest,status,queued_at,node_counts_json,last_event_storage_id) SELECT '018f0000-0000-7000-8000-000000000003',location_id,target,snapshot_id,'job','manual','018f0000-0000-7000-8000-000000000003','admin','[]','{\"selection\":[\"orders\"]}',TRUE,'digest','queued',published_at,'{}',1 FROM dgn_snapshots",
            ] {
                (tx, _) = query(tx, sql, vec![]).await.expect("seed");
            }
            commit(tx).await.expect("commit");
            let plan = plan_migration(store, &DAGNET_SCHEMA).await.expect("plan");
            assert_eq!(
                plan.components,
                [
                    (
                        "core",
                        MigrationPlan::Upgrade {
                            from: 34,
                            to: test_case.expected_version,
                            names: vec![
                                "0035_rewrite_history_in_request".into(),
                                "0036_registered_kinds".into(),
                                "0037_cli_session_idle".into(),
                                "0038_publisher_scope".into(),
                                "0039_location_work_expiry".into(),
                                "0040_calendar_renewals".into(),
                                "0041_worker_inventory".into(),
                                "0042_node_resources".into(),
                                "0043_remote_workers".into()
                            ]
                        }
                    ),
                    (
                        "publications",
                        MigrationPlan::Upgrade {
                            from: 34,
                            to: 38,
                            names: vec![
                                "0035_publications".into(),
                                "0036_publication_approvals".into(),
                                "0037_publication_publisher".into(),
                                "0038_publication_retirement".into()
                            ]
                        }
                    ),
                    (
                        "events",
                        MigrationPlan::Upgrade {
                            from: 34,
                            to: 36,
                            names: vec![
                                "0035_events".into(),
                                "0036_event_retention_indexes".into()
                            ]
                        }
                    ),
                    (
                        "results",
                        MigrationPlan::Upgrade {
                            from: 34,
                            to: 35,
                            names: vec!["0035_results".into()]
                        }
                    )
                ]
            );
            migrate_store(store).await.expect("upgrade");
            migrate_store(store).await.expect("reopen");
            assert_eq!(
                listed_names(store, test_case.catalog_query).await,
                ["dgn_location_work_expiry"]
            );
            let tx = begin(store, TransactionMode::Read).await.expect("read");
            let (tx, rows) = query(tx, "SELECT CAST(request_json AS TEXT) AS request, sandbox_worker_session_id FROM dgn_runs JOIN dgn_snapshots USING(snapshot_id)", vec![]).await.expect("read migrated request");
            assert!(rows[0]["sandbox_worker_session_id"].is_null());
            commit(tx).await.expect("finish");
            let request: serde_json::Value =
                serde_json::from_str(rows[0]["request"].as_str().expect("text")).expect("request");
            assert_eq!(
                request,
                serde_json::json!({"selection":["orders"], "rewrite_history":true}),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_fresh_store_when_opened_twice_then_core_publications_and_events_are_installed() {
    let test_cases = [
        CoreTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            catalog_query: "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            expected_version: 43,
        },
        CoreTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            catalog_query: "SELECT table_name AS name FROM information_schema.tables WHERE table_schema=current_schema() AND table_type='BASE TABLE'",
            expected_version: 43,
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
                    concurrent_indexes: &checkout(CORE.concurrent_indexes),
                    ..CORE
                };
                assert_eq!(component_digest(&component, postgres), CHECKSUM);
            }
            let plan = || plan_migration(store, &DAGNET_SCHEMA);
            assert_eq!(
                plan().await.expect("dry run").components,
                [
                    (
                        "core",
                        MigrationPlan::Create {
                            version: test_case.expected_version
                        }
                    ),
                    ("publications", MigrationPlan::Create { version: 38 }),
                    ("events", MigrationPlan::Create { version: 36 }),
                    ("results", MigrationPlan::Create { version: 35 })
                ]
            );
            migrate_store(store).await.expect("create");
            migrate_store(store).await.expect("reopen");
            assert_eq!(
                plan().await.expect("current").components,
                [
                    (
                        "core",
                        MigrationPlan::Current {
                            version: test_case.expected_version
                        }
                    ),
                    ("publications", MigrationPlan::Current { version: 38 }),
                    ("events", MigrationPlan::Current { version: 36 }),
                    ("results", MigrationPlan::Current { version: 35 })
                ]
            );
            let tx = begin(store, TransactionMode::Read).await.expect("read");
            let (tx, rows) = query(tx, test_case.catalog_query, vec![])
                .await
                .expect("catalog");
            let (tx, components) = query(
                tx,
                "SELECT component, checksum FROM dgn_schema_components ORDER BY component",
                vec![],
            )
            .await
            .expect("components");
            commit(tx).await.expect("finish");
            assert_eq!(
                rows.len(),
                65,
                "{}: 56 core tables, three publication tables, three result tables, one event log and two version tables",
                test_case.description
            );
            assert!(rows.iter().all(|row| {
                row["name"]
                    .as_str()
                    .expect("table name")
                    .starts_with("dgn_")
            }));
            assert!(
                rows.iter()
                    .any(|row| row["name"] == "dgn_development_locations")
            );
            assert_eq!(components.len(), 4);
            assert_eq!(components[3]["component"], "results");
            assert_eq!(components[1]["component"], "events");
            assert_eq!(components[2]["component"], "publications");
            assert_eq!(components[0]["component"], "core");
            assert_eq!(components[0]["checksum"], CHECKSUM);
            close_test_store(fixture).await;
        });
    }
}
