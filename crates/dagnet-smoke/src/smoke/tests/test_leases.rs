use crate::smoke::tests::test_types::LeaseTestCase;
use dagnet_control::resources::constants::LOCAL_HOST as HOST;
use dagnet_control::resources::main::{
    claim_task::claim_task, enqueue_task::enqueue_task, finish_task::finish_task,
    heartbeat::heartbeat, install_resources::install_resources, task_status::task_status,
};
use dagnet_control::resources::models::{
    Demand, Enforcement, Heartbeat, QueuedTask, ResourceUnit, TaskOutcome, TaskRequest,
};
use dagnet_store::store::main::{open_store_with::open_store_with, query::query, write::write};
use uuid::Uuid;

#[test]
fn given_a_busy_worker_when_claims_compete_then_capacity_and_incarnations_are_fenced()
-> Result<(), Box<dyn std::error::Error>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let test_cases = [
                LeaseTestCase {
                    description: "fractional",
                    amount: 500_000,
                    expected_claims: 2,
                },
                LeaseTestCase {
                    description: "exclusive",
                    amount: 1_000_000,
                    expected_claims: 1,
                },
                LeaseTestCase {
                    description: "share limit",
                    amount: 250_000,
                    expected_claims: 2,
                },
            ];
            for test_case in test_cases {
                let directory = tempfile::tempdir()?;
                let path = directory.path().join("control.db");
                let store = open_store_with(path.to_str().ok_or("UTF-8 path")?, HOST).await?;
                install_resources(&store).await?;
                let worker = Heartbeat {
                    worker_id: Uuid::now_v7(),
                    environment: None,
                    pool: "compute".into(),
                    enforcement: Enforcement::Watchdog,
                    units: vec![ResourceUnit {
                        unit_id: "gpu:0".into(),
                        kind: "gpu".into(),
                        capacity_micros: 1_000_000,
                        divisible: true,
                        memory_bytes: 16,
                        live_free_bytes: Some(16),
                        max_shares: Some(2),
                        attributes: Default::default(),
                    }],
                };
                heartbeat(&store, &worker).await?;
                let mut task = QueuedTask {
                    task_id: Uuid::now_v7(),
                    pool: worker.pool.clone(),
                    placement_timeout_ms: 120_000,
                    request: TaskRequest {
                        node: "orders".into(),
                        invocation: None,
                        resources: [(
                            "gpu".into(),
                            Demand {
                                amount_micros: test_case.amount,
                                memory_bytes: 6,
                                attributes: Default::default(),
                            },
                        )]
                        .into(),
                    },
                };
                for _ in 0..3 {
                    task.task_id = Uuid::now_v7();
                    enqueue_task(&store, &task, &[]).await?;
                }
                let (a, b, c) = tokio::join!(
                    claim_task(&store, (worker.worker_id, &worker.pool)),
                    claim_task(&store, (worker.worker_id, &worker.pool)),
                    claim_task(&store, (worker.worker_id, &worker.pool))
                );
                let claims: Vec<_> = [a?, b?, c?].into_iter().flatten().collect();
                assert_eq!(
                    claims.len(),
                    test_case.expected_claims,
                    "{}",
                    test_case.description
                );
                finish_task(&store, (&claims[0], "compute", TaskOutcome::Succeeded)).await?;
                assert_eq!(
                    task_status(&store, (claims[0].task_id, "compute"))
                        .await?
                        .as_deref(),
                    Some("succeeded")
                );
                assert_eq!(
                    task_status(&store, (claims[0].task_id, "other")).await?,
                    None
                );
                assert!(
                    finish_task(&store, (&claims[0], "compute", TaskOutcome::Succeeded))
                        .await
                        .is_err()
                );
                let last = claim_task(&store, (worker.worker_id, &worker.pool))
                    .await?
                    .ok_or("expected a grant")?;
                write(&store, |tx| {
                    query(tx, "UPDATE {prefix}resource_pools SET expires_ms=0", vec![])
                })
                .await?;
                assert!(heartbeat(&store, &worker).await.is_err());
                assert_eq!(
                    task_status(&store, (last.task_id, "compute"))
                        .await?
                        .as_deref(),
                    Some("waiting")
                );
                assert!(
                    finish_task(&store, (&last, "compute", TaskOutcome::Succeeded))
                        .await
                        .is_err()
                );
                let replacement = Heartbeat {
                    worker_id: Uuid::now_v7(),
                    ..worker
                };
                heartbeat(&store, &replacement).await?;
                let recovered = claim_task(&store, (replacement.worker_id, &replacement.pool))
                    .await?
                    .ok_or("expected a grant")?;
                assert_ne!(recovered.task_id, claims[0].task_id);
                assert_ne!(recovered.lease_id, last.lease_id);
                assert!(
                    finish_task(&store, (&last, "compute", TaskOutcome::Succeeded))
                        .await
                        .is_err()
                );
                finish_task(&store, (&recovered, "compute", TaskOutcome::Succeeded)).await?;
            }
            Ok(())
        })
}
