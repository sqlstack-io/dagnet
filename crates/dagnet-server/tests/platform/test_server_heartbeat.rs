use crate::platform::helpers::{check_in, heartbeats, installation, listed};
use crate::platform::test_types::HeartbeatTestCase;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use chrono::{DurationRound, TimeDelta, Utc};
use dagnet_server::events::constants::OBSERVATION_WINDOW_SECONDS;
use dagnet_server::health::models::ServerHealth;
use dagnet_server::platform::main::maintenance::retain_control::retain_control;
use dagnet_server::platform::models::ControlRetention;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::Parameter;
use dagnet_store::store::testing::{set_database_clock, with_database_clock};

#[test]
fn given_servers_checking_in_when_one_checks_in_twice_in_a_window_and_another_ages_past_retention_then_each_window_is_stored_once_and_retention_drops_only_the_old()
 {
    let retention = ControlRetention {
        run_summary_days: 90,
        scheduler_event_days: 30,
        heartbeat_days: 2,
    };
    let test_cases = [
        HeartbeatTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_heartbeats: [1, 2, 1],
        },
        HeartbeatTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_heartbeats: [1, 2, 1],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(test_store) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &test_store.store;
            migrate_store(store).await.expect("migrate");
            let installation_id = installation(store).await;
            let scheduler = ServerHealth::new("1.2.3", true);
            let web = ServerHealth::new("1.2.3", false);

            let window = TimeDelta::seconds(OBSERVATION_WINDOW_SECONDS);
            let end = Utc::now().duration_trunc(window).expect("window boundary");
            with_database_clock(end - window, async {
                check_in(store, installation_id, &scheduler, true).await;
                set_database_clock(end - TimeDelta::milliseconds(1));
                check_in(store, installation_id, &scheduler, true).await;
            })
            .await;
            assert_eq!(
                heartbeats(store).await,
                test_case.expected_heartbeats[0],
                "a second check-in in the same window adds nothing on {}",
                test_case.description
            );
            assert_eq!(
                listed(store).await,
                vec![(scheduler.server_id(), Some(true), Some("1.2.3".to_owned()))],
                "the problems read lists the server, its role and version on {}",
                test_case.description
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
                test_case.expected_heartbeats[1],
                "another server's check-in is its own on {}",
                test_case.description
            );

            retain_control(store, retention, &[]).await.expect("retain");
            assert_eq!(
                heartbeats(store).await,
                test_case.expected_heartbeats[2],
                "a check-in older than heartbeat_days goes on {}",
                test_case.description
            );
            assert_eq!(
                listed(store).await,
                vec![(web.server_id(), Some(false), Some("1.2.3".to_owned()))],
                "the newer check-in stays on {}",
                test_case.description
            );
            close_test_store(test_store).await;
        });
    }
}
