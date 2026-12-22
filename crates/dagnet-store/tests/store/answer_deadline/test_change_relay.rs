//! The change relay keeps relaying through a LISTEN session that went silent and through notifications this server can't read.

use std::time::Duration;

use futures_util::StreamExt;

use crate::answer_deadline::helpers::notify_change;
use crate::answer_deadline::test_types::ChangeRelayTestCase;
use crate::silence::silencing_proxy;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_store::store::main::relay_changes::relay_changes;

#[test]
fn given_a_silent_listen_session_or_an_unreadable_notification_when_relaying_then_later_changes_still_reach_observers()
 {
    let test_cases = [
        ChangeRelayTestCase {
            description: "a LISTEN session whose connection went silent",
            payloads: &[],
            silence_listener: true,
            expected_relay_running: true,
        },
        ChangeRelayTestCase {
            description: "a notification from a newer server this one can't read",
            payloads: &[
                r#"{"TopicFromANewerServer":{"location_id":"0"}}"#,
                "not JSON",
            ],
            silence_listener: false,
            expected_relay_running: true,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Postgres).await else {
                return;
            };
            migrate_store(&fixture.store).await.expect("migrate");
            let proxy = silencing_proxy(&fixture.store).await;
            let (sender, listener) =
                dagnet_store::store::main::subscribe_changes::subscribe_changes(
                    &dagnet_store::store::models::ControlStore::Postgres(
                        dagnet_store::store::models::PostgresStore {
                            pool: proxy.pool.clone(),
                            host: crate::store_helpers::HOST,
                        },
                    ),
                )
                .await
                .expect("listen through proxy");
            let mut observed = sender.subscribe();
            let relaying = tokio::spawn(relay_changes(
                fixture.store.clone(),
                (listener, sender),
                (
                    (Duration::from_millis(200), Duration::from_millis(500)),
                    0u32,
                ),
            ));
            proxy
                .silence
                .send(test_case.silence_listener)
                .expect("silence the listener's flow");
            for payload in test_case.payloads {
                notify_change(&fixture.store, payload).await;
            }
            let resync = tokio::time::timeout(Duration::from_secs(10), observed.recv())
                .await
                .map(Result::ok);
            assert_eq!(
                resync,
                Ok(Some(0u32)),
                "{}: observers refetch",
                test_case.description
            );
            tokio::time::sleep(Duration::from_secs(3)).await;
            let observed = observed.resubscribe();
            notify_change(
                &fixture.store,
                &serde_json::to_string(&1u32).expect("payload"),
            )
            .await;
            let later = tokio::time::timeout(
                Duration::from_secs(10),
                futures_util::stream::unfold(observed, |mut observed| async move {
                    observed
                        .recv()
                        .await
                        .ok()
                        .map(|message| (message, observed))
                })
                .filter(|message| std::future::ready(*message != 0u32))
                .boxed()
                .next(),
            )
            .await;
            assert_eq!(
                (later, !relaying.is_finished()),
                (Ok(Some(1u32)), test_case.expected_relay_running),
                "{}: a later change reaches observers",
                test_case.description
            );
            relaying.abort();
            proxy.task.abort();
            proxy.pool.close().await;
            close_test_store(fixture).await;
        });
    }
}
