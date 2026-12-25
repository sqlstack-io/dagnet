use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::events::main::recent_servers::recent_servers;
use dagnet_server::health::models::ServerHealth;
use dagnet_server::platform::main::maintenance::retain_control::retain_control;
use dagnet_server::platform::main::maintenance::server_heartbeat::server_heartbeat;
use dagnet_server::platform::models::ControlRetention;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use uuid::Uuid;

async fn installation(store: &ControlStore) -> Uuid {
    let (transaction, rows) = query(
        begin(store, TransactionMode::Read).await.expect("begin"),
        "SELECT installation_id FROM {prefix}installation WHERE singleton=1",
        vec![],
    )
    .await
    .expect("installation");
    commit(transaction).await.expect("commit");
    serde_json::from_value(rows[0]["installation_id"].clone()).expect("installation id")
}

async fn check_in(
    store: &ControlStore,
    installation_id: Uuid,
    server: &ServerHealth,
    scheduler: bool,
) {
    write(store, |transaction| async move {
        Ok((
            server_heartbeat(transaction, installation_id, (server, scheduler)).await?,
            (),
        ))
    })
    .await
    .expect("check in");
}

async fn heartbeats(store: &ControlStore) -> i64 {
    let (transaction, rows) = query(
        begin(store, TransactionMode::Read).await.expect("begin"),
        "SELECT COUNT(*) AS n FROM {prefix}lifecycle_event_log WHERE producer='platform' AND event_type='platform_heartbeat'",
        vec![],
    )
    .await
    .expect("count");
    commit(transaction).await.expect("commit");
    rows[0]["n"].as_i64().expect("count")
}

/// The servers the problems read lists, by ID, with whether each runs the scheduler.
async fn listed(store: &ControlStore) -> Vec<(Uuid, Option<bool>, Option<String>)> {
    let (transaction, servers) = recent_servers::<serde_json::Value, serde_json::Value>(
        begin(store, TransactionMode::Read).await.expect("begin"),
    )
    .await
    .expect("recent servers");
    commit(transaction).await.expect("commit");
    servers
        .into_iter()
        .map(|s| (s.server_id, s.scheduler, s.version))
        .collect()
}

#[test]
fn given_servers_checking_in_when_one_checks_in_twice_in_a_window_and_another_ages_past_retention_then_each_window_is_stored_once_and_retention_drops_only_the_old()
 {
    let retention = ControlRetention {
        run_summary_days: 90,
        scheduler_event_days: 30,
        heartbeat_days: 2,
    };
    for backend in [Backend::Sqlite, Backend::Postgres] {
        run(async {
            let Some(test_store) = open_test_store(backend).await else {
                return;
            };
            let store = &test_store.store;
            migrate_store(store).await.expect("migrate");
            let installation_id = installation(store).await;
            let scheduler = ServerHealth::new("1.2.3", true);
            let web = ServerHealth::new("1.2.3", false);

            check_in(store, installation_id, &scheduler, true).await;
            check_in(store, installation_id, &scheduler, true).await;
            assert_eq!(
                heartbeats(store).await,
                1,
                "a second check-in in the same window adds nothing on {backend:?}"
            );
            assert_eq!(
                listed(store).await,
                vec![(scheduler.server_id(), Some(true), Some("1.2.3".to_owned()))],
                "the problems read lists the server, its role and version on {backend:?}"
            );

            // The scheduler's check-in is three days old; the web-only server checks in now.
            write(store, |transaction| async move {
                let now = transaction.now;
                let (transaction, _) = query(
                    transaction,
                    "UPDATE {prefix}lifecycle_event_log SET occurred_at=$1 WHERE event_type='platform_heartbeat'",
                    vec![Parameter::Time(now - chrono::TimeDelta::days(3))],
                )
                .await?;
                Ok((transaction, ()))
            })
            .await
            .expect("age");
            check_in(store, installation_id, &web, false).await;
            assert_eq!(
                heartbeats(store).await,
                2,
                "another server's check-in is its own on {backend:?}"
            );

            retain_control(store, retention, &[]).await.expect("retain");
            assert_eq!(
                heartbeats(store).await,
                1,
                "a check-in older than heartbeat_days goes on {backend:?}"
            );
            assert_eq!(
                listed(store).await,
                vec![(web.server_id(), Some(false), Some("1.2.3".to_owned()))],
                "the newer check-in stays on {backend:?}"
            );
            close_test_store(test_store).await;
        });
    }
}
