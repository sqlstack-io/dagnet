use crate::publication::test_types::PublicationTestCase;
#[path = "test_types.rs"]
mod test_types;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_core::snapshot::models::{PreparedNode, PreparedSnapshot};
use dagnet_store::snapshots::main::{
    complete_publication::complete_publication, pending_publication::pending_publication,
    publication_status::publication_status, record_publication::record_publication,
    request_publication::request_publication,
};
use dagnet_store::snapshots::models::{Source, Target};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, read_records::read_records, write::write};
use dagnet_store::store::models::Parameter;
use dagnet_store::store::types::Row;
use uuid::Uuid;

#[test]
fn given_two_names_when_compilation_fails_or_repeats_then_generations_stay_independent() {
    let test_cases = [
        PublicationTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_generations: [1, 1, 2],
        },
        PublicationTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_generations: [1, 1, 2],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let target = Target {
                location_id: Uuid::now_v7(),
                target: "dev".into(),
                allow_named_snapshots: true,
            };
            write(store,|tx|async {let now=tx.now;let (tx,_)=query(tx,"INSERT INTO dgn_locations(location_id,name,created_by,created_at) VALUES ($1,'orders','admin',$2)",vec![Parameter::Id(target.location_id),Parameter::Time(now)]).await?;Ok((tx,()))}).await.expect("location");
            let source = Source {
                code_hash: "a".repeat(64),
                env_hash: "b".repeat(64),
                size: 1,
                uri: "file:///orders".into(),
                etag: "first".into(),
                branch: Some("feature/orders".into()),
                commit: None,
                dirty: true,
                pin_queued: false,
            };
            let disabled = Target {
                allow_named_snapshots: false,
                ..target.clone()
            };
            assert!(
                request_publication(store, &disabled, "review", &source)
                    .await
                    .expect_err("off")
                    .to_string()
                    .contains("allow_named_snapshots")
            );
            let mut ids = Vec::new();
            for (index, (name, key)) in [
                ("default", "orders"),
                ("review", "items"),
                ("review", "items"),
            ]
            .into_iter()
            .enumerate()
            {
                let id = request_publication(store, &target, name, &source)
                    .await
                    .expect("submit");
                ids.push(id);
                let pending = pending_publication(store, &target)
                    .await
                    .expect("read")
                    .expect("pending");
                assert_eq!(pending["source"]["branch"], "feature/orders");
                assert_eq!(pending["snapshot_id"], id.to_string());
                let graph = PreparedSnapshot {
                    nodes: [(
                        key.into(),
                        PreparedNode {
                            kind: "asset".into(),
                            hash: key.into(),
                            definition: vec![1],
                            sources: Default::default(),
                        },
                    )]
                    .into(),
                    documents: Default::default(),
                    manifest_digest: "digest".into(),
                };
                assert_eq!(
                    complete_publication(store, (&target, name, id), Ok(&graph), |tx, _| async {
                        Ok(tx)
                    })
                    .await
                    .expect("compile"),
                    Some(test_case.expected_generations[index]),
                    "{}",
                    test_case.description
                );
                assert_eq!(
                    complete_publication(store, (&target, name, id), Err("late"), |tx, _| async {
                        Ok(tx)
                    })
                    .await
                    .expect("retry"),
                    Some(test_case.expected_generations[index])
                );
                let bad = request_publication(store, &target, name, &source)
                    .await
                    .expect("bad");
                assert_eq!(
                    complete_publication(
                        store,
                        (&target, name, bad),
                        Err("broken"),
                        |tx, _| async { Ok(tx) }
                    )
                    .await
                    .expect("failure"),
                    None
                );
                assert_eq!(
                    complete_publication(store, (&target, name, bad), Ok(&graph), |tx, _| async {
                        Ok(tx)
                    })
                    .await
                    .expect("late success"),
                    None
                );
                assert_eq!(
                    publication_status(store, &target, name, bad)
                        .await
                        .expect("status")
                        .expect("record")["error"],
                    "broken"
                );
            }
            let current: Vec<Row> = read_records(
                store,
                "SELECT snapshot_id FROM dgn_current_snapshots",
                vec![],
            )
            .await
            .expect("scheduled");
            assert_eq!(current.len(), 1);
            assert_eq!(current[0]["snapshot_id"], ids[0].to_string());
            let changes: Vec<Row> = read_records(
                store,
                "SELECT snapshot_id,change_kind FROM dgn_snapshot_changes ORDER BY subject_key",
                vec![],
            )
            .await
            .expect("diff");
            assert_eq!(changes.len(), 2);
            assert_eq!(changes[0]["snapshot_id"], ids[1].to_string());
            assert_eq!(changes[0]["change_kind"], "added");
            let id = request_publication(store, &disabled, "default", &source)
                .await
                .expect("host checkout");
            let scope = (&disabled, "default", id);
            let rollback = write::<(), _, _>(store, |tx| async {
                let (_tx, stored) = record_publication(tx, scope, Ok(42)).await?;
                assert_eq!(stored.branch, source.branch);
                Err(ControlError::Invalid("projection failed".into()))
            })
            .await;
            assert_eq!(
                rollback.expect_err("rolled back").to_string(),
                ControlError::Invalid("projection failed".into()).to_string()
            );
            assert_eq!(
                pending_publication(store, &disabled)
                    .await
                    .expect("pending")
                    .expect("retry")["snapshot_id"],
                id.to_string()
            );
            write(store, |tx| record_publication(tx, scope, Ok(42)))
                .await
                .expect("commit host generation");
            assert!(matches!(
                write(store, |tx| record_publication(tx, scope, Err("late"))).await,
                Err(ControlError::Fenced(_))
            ));
            assert_eq!(
                publication_status(store, &disabled, "default", id)
                    .await
                    .expect("status")
                    .expect("committed")["generation"],
                42
            );
            close_test_store(fixture).await;
        });
    }
}
