use crate::smoke::tests::test_types::PublicationTestCase;
use dagnet_control::publication::main::{
    complete_publication::complete_publication, current_generation::current_generation,
    install_publications::install_publications, pending_publication::pending_publication,
    publication_status::publication_status, request_publication::request_publication,
    retire_snapshots::retire_snapshots,
};
use dagnet_control::publication::models::{Source, Target};
use dagnet_control::resources::constants::LOCAL_HOST;
use dagnet_store::store::main::open_store_with::open_store_with;
use dagnet_store::store::main::{query::query, read_records::read_records, write::write};
use serde_json::json;
use std::num::NonZeroU32;
use uuid::Uuid;

#[test]
fn given_named_snapshots_when_compile_fails_then_keep_each_previous_generation()
-> Result<(), Box<dyn std::error::Error>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let directory = tempfile::tempdir()?;
            let path = directory.path().join("control.db");
            let store = open_store_with(path.to_str().ok_or("UTF-8 path")?, LOCAL_HOST).await?;
            install_publications(&store).await?;
            let mut target = Target {
                location_id: Uuid::now_v7(),
                target: "dev".into(),
                allow_named_snapshots: false,
            };
            let source = Source {
                code_hash: "a".repeat(64),
                env_hash: "b".repeat(64),
                size: 42,
                uri: "file:///bundles/orders".into(),
                etag: "orders".into(),
                branch: Some("orders/fix".into()),
                commit: None,
                dirty: true,
            };
            assert!(
                request_publication(&store, &target, "orders_fix", &source)
                    .await
                    .is_err()
            );
            assert!(
                current_generation(&store, &target, "default")
                    .await?
                    .is_none()
            );
            target.allow_named_snapshots = true;
            let test_cases = [
                PublicationTestCase {
                    description: "first scheduled",
                    name: "default",
                    result: Ok(()),
                    expected_generation: Some(1),
                    expected_current: 1,
                },
                PublicationTestCase {
                    description: "first branch",
                    name: "orders_fix",
                    result: Ok(()),
                    expected_generation: Some(1),
                    expected_current: 1,
                },
                PublicationTestCase {
                    description: "invalid branch",
                    name: "orders_fix",
                    result: Err("invalid job"),
                    expected_generation: None,
                    expected_current: 1,
                },
                PublicationTestCase {
                    description: "second branch",
                    name: "orders_fix",
                    result: Ok(()),
                    expected_generation: Some(2),
                    expected_current: 2,
                },
            ];
            for test_case in test_cases {
                let name = test_case.name;
                let id = request_publication(&store, &target, name, &source).await?;
                let work = pending_publication(&store, &target)
                    .await?
                    .ok_or("missing request")?;
                assert_eq!(work["snapshot_id"], id.to_string());
                let plan = json!({"order":["orders"]});
                let generation = complete_publication(
                    &store,
                    &target,
                    (name, id),
                    test_case.result.map(|()| &plan),
                )
                .await?;
                assert_eq!(
                    generation, test_case.expected_generation,
                    "{}",
                    test_case.description
                );
                let status = publication_status(&store, &target, name, id)
                    .await?
                    .ok_or("missing status")?;
                assert_eq!(status["generation"].as_i64(), generation);
                assert_eq!(status["error"].as_str(), test_case.result.err());
                assert!(pending_publication(&store, &target).await?.is_none());
                assert!(
                    complete_publication(&store, &target, (name, id), Ok(&plan))
                        .await
                        .is_err()
                );
                let current = current_generation(&store, &target, name)
                    .await?
                    .ok_or("missing generation")?;
                assert_eq!(current["generation"], test_case.expected_current);
                assert_eq!(
                    current_generation(&store, &target, "default")
                        .await?
                        .ok_or("missing default")?["generation"],
                    1
                );
            }
            let days = NonZeroU32::new(30).ok_or("retention")?;
            write(&store, |tx| async move {
                let (tx, _) =
                    query(tx, "UPDATE {prefix}publications SET completed_ms=0", vec![]).await?;
                Ok((tx, ()))
            })
            .await?;
            // A recent run protects old code, even if nobody has republished it.
            assert!(retire_snapshots(&store, &target, days).await?.is_empty());
            write(&store, |tx| async move {
                let (tx, _) = query(
                    tx,
                    "UPDATE {prefix}current_snapshots SET last_used_ms=0",
                    vec![],
                )
                .await?;
                Ok((tx, ()))
            })
            .await?;
            let retired = retire_snapshots(&store, &target, days).await?;
            assert_eq!(retired.len(), 1);
            assert_eq!(retired[0]["name"], "orders_fix");
            assert!(
                current_generation(&store, &target, "orders_fix")
                    .await?
                    .is_none()
            );
            assert!(
                current_generation(&store, &target, "default")
                    .await?
                    .is_some()
            );
            assert!(
                read_records::<serde_json::Value>(
                    &store,
                    "SELECT bundle_uri FROM {prefix}bundle_cleanup",
                    vec![]
                )
                .await?
                .is_empty()
            );
            assert!(retire_snapshots(&store, &target, days).await?.is_empty());
            Ok(())
        })
}
