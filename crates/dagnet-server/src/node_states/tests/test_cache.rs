//! A held view pushes only what changed, asks clients to refetch a large change, and is dropped by a signal nobody watches.

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::changes::models::ChangeTopic;
use crate::changes::types::ChangeMessage;
use crate::node_states::_helpers::bodies::{nodes_json, states_json};
use crate::node_states::_helpers::views::{current_view, refresh_view, target_cache, watch_target};
use crate::node_states::constants::MAX_PUSHED_NODE_STATES;
use crate::node_states::main::start_node_states::start_node_states;
use crate::node_states::tests::helpers::{runtime, set_states, states, unread_store};
use crate::node_states::tests::test_types::{
    CheckUpdateTestCase, HeldTargetTestCase, PendingReadTestCase, PushedStatesTestCase, SetStates,
};
use dagnet_core::digest::main::sha256_hex::sha256_hex;

#[test]
fn given_unchanged_states_when_a_check_finishes_then_only_people_receive_the_new_result() {
    let test_cases = [
        CheckUpdateTestCase {
            description: "new result with the same aggregate",
            target: "checks",
            expected_version: 2,
            expected_checks: json!([{"event_id": 2}]),
        },
        CheckUpdateTestCase {
            description: "no new result",
            target: "development",
            expected_version: 1,
            expected_checks: Value::Null,
        },
    ];
    for test_case in test_cases {
        runtime().block_on(async {
            let directory = tempfile::tempdir().expect("directory");
            let store = unread_store(&directory).await;
            let scope = (Uuid::now_v7(), test_case.target);
            set_states(scope.0, states(1, 1));
            let (cache, _) =
                start_node_states::<SetStates>(&store, &tokio::sync::broadcast::channel(1).0);
            let mut updates = cache.updates.subscribe();
            let (_view, _watch) = current_view(&cache, scope, None).await.expect("first view");
            let entry = target_cache(&cache, scope);
            refresh_view(&cache, scope, (&entry, true))
                .await
                .expect("refresh");
            let update = updates.try_recv().expect("check update");
            let location: Value = serde_json::from_str(&update.data).expect("location JSON");
            let person: Value = serde_json::from_str(&update.person_data.unwrap_or(update.data))
                .expect("person JSON");
            assert_eq!(
                (
                    location.get("checks"),
                    &person["states"],
                    &person["previous_version"],
                    &person["version"],
                    &person["checks"]
                ),
                (
                    None,
                    &json!({}),
                    &json!(1),
                    &json!(test_case.expected_version),
                    &test_case.expected_checks
                ),
                "{}",
                test_case.description
            );
        });
    }
}

#[test]
fn given_many_changed_nodes_when_states_refresh_then_large_changes_ask_clients_to_refetch() {
    let test_cases = [
        PushedStatesTestCase {
            description: "a few changed nodes are pushed",
            changed: 3,
            expected_pushed: Some(3),
        },
        PushedStatesTestCase {
            description: "exactly the push limit is still pushed",
            changed: MAX_PUSHED_NODE_STATES,
            expected_pushed: Some(MAX_PUSHED_NODE_STATES),
        },
        PushedStatesTestCase {
            description: "one more than the limit is announced in full",
            changed: MAX_PUSHED_NODE_STATES + 1,
            expected_pushed: None,
        },
    ];
    for test_case in test_cases {
        runtime().block_on(async {
            let directory = tempfile::tempdir().expect("directory");
            let store = unread_store(&directory).await;
            let location = Uuid::now_v7();
            let total = MAX_PUSHED_NODE_STATES + 10;
            set_states(location, states(total, 1));
            let (cache, _) =
                start_node_states::<SetStates>(&store, &tokio::sync::broadcast::channel(1).0);
            let mut updates = cache.updates.subscribe();
            let (held, _) = current_view(&cache, (location, "development"), None)
                .await
                .expect("first view");
            let mut changed = states(total, 1);
            changed
                .values_mut()
                .take(test_case.changed)
                .for_each(|value| *value = 2);
            set_states(location, changed);
            let entry = target_cache(&cache, (location, "development"));
            let view = refresh_view(&cache, (location, "development"), (&entry, true))
                .await
                .expect("refresh");
            let update: Value =
                serde_json::from_str(&updates.recv().await.expect("update").data).expect("JSON");
            assert_eq!(
                (
                    held.version,
                    view.version,
                    &update["previous_version"],
                    update["states"].as_object().map(serde_json::Map::len),
                    update["full"].as_bool(),
                ),
                (
                    1,
                    2,
                    &json!(1),
                    test_case.expected_pushed,
                    test_case.expected_pushed.is_none().then_some(true),
                ),
                "{}",
                test_case.description
            );
        });
    }
}

#[test]
fn given_a_pending_read_when_publication_signals_arrive_then_readers_share_one_catalog() {
    let test_cases = [
        PendingReadTestCase {
            description: "a reader sees the new snapshot before its publication signal",
            topic: ChangeTopic::Snapshot,
            expected_shared: true,
        },
        PendingReadTestCase {
            description: "a reader starts loading between the snapshot and node status signals",
            topic: ChangeTopic::NodeStatus,
            expected_shared: true,
        },
    ];
    for test_case in test_cases {
        runtime().block_on(async {
            let directory = tempfile::tempdir().expect("directory");
            let store = unread_store(&directory).await;
            let scope = (Uuid::now_v7(), "development");
            let changes = tokio::sync::broadcast::channel(16).0;
            let (cache, task) = start_node_states::<SetStates>(&store, &changes);
            let entry = target_cache(&cache, scope);
            let lock = entry.refresh.lock().await;
            let mut read = std::pin::pin!(current_view(&cache, scope, None));
            assert!(futures_util::poll!(&mut read).is_pending());
            changes
                .send(ChangeMessage::Changed {
                    location_id: scope.0,
                    target_hash: sha256_hex(scope.1.as_bytes()),
                    topic: test_case.topic,
                })
                .expect("signal");
            let mut refresh = std::pin::pin!(task);
            assert!(futures_util::poll!(&mut refresh).is_pending());
            drop(lock);
            let (first, _) = read.await.expect("pending read");
            let (next, _) = current_view(&cache, scope, None).await.expect("next read");
            assert_eq!(
                std::sync::Arc::ptr_eq(&first.catalog, &next.catalog),
                test_case.expected_shared,
                "{}",
                test_case.description
            );
        });
    }
}

#[test]
fn given_a_loaded_view_when_a_signal_arrives_during_serialization_then_readers_share_the_body() {
    let test_cases = [
        PendingReadTestCase {
            description: "node status changes while both responses are pending",
            topic: ChangeTopic::NodeStatus,
            expected_shared: true,
        },
        PendingReadTestCase {
            description: "the snapshot signal arrives while both responses are pending",
            topic: ChangeTopic::Snapshot,
            expected_shared: true,
        },
    ];
    for test_case in test_cases {
        runtime().block_on(async {
            let directory = tempfile::tempdir().expect("directory");
            let store = unread_store(&directory).await;
            let scope = (Uuid::now_v7(), "development");
            let changes = tokio::sync::broadcast::channel(16).0;
            let (cache, task) = start_node_states::<SetStates>(&store, &changes);
            let (first, _hold) = current_view(&cache, scope, None).await.expect("first read");
            let mut writing = Box::pin(futures_util::future::join(
                first.catalog.body.get_or_init(std::future::pending),
                first.states_body.get_or_init(std::future::pending),
            ));
            assert!(futures_util::poll!(&mut writing).is_pending());
            let mut nodes = std::pin::pin!(nodes_json(&first));
            let mut states = std::pin::pin!(states_json(&first));
            assert!(futures_util::poll!(&mut nodes).is_pending());
            assert!(futures_util::poll!(&mut states).is_pending());
            changes
                .send(ChangeMessage::Changed {
                    location_id: scope.0,
                    target_hash: sha256_hex(scope.1.as_bytes()),
                    topic: test_case.topic,
                })
                .expect("signal");
            let mut refresh = std::pin::pin!(task);
            assert!(futures_util::poll!(&mut refresh).is_pending());
            let (next, _) = current_view(&cache, scope, None).await.expect("next read");
            drop(writing);
            nodes.await.expect("list response");
            states.await.expect("states response");
            assert_eq!(
                std::sync::Arc::ptr_eq(&first, &next),
                test_case.expected_shared,
                "{}",
                test_case.description
            );
        });
    }
}

#[test]
fn given_held_node_states_when_a_signal_names_their_target_then_only_watched_targets_stay_held() {
    let test_cases = [
        HeldTargetTestCase {
            description: "a target nobody watches is dropped and read again on the next request",
            watched: false,
            pending: (false, false),
            expected_held_and_refreshed: (false, false),
        },
        HeldTargetTestCase {
            description: "a watched target stays held and refreshes",
            watched: true,
            pending: (false, false),
            expected_held_and_refreshed: (true, true),
        },
        HeldTargetTestCase {
            description: "an unwatched target with a refresh pending stays held until it finishes",
            watched: false,
            pending: (false, true),
            expected_held_and_refreshed: (true, false),
        },
        HeldTargetTestCase {
            description: "an unwatched target with another refresh pass due stays held and refreshes",
            watched: false,
            pending: (true, false),
            expected_held_and_refreshed: (true, true),
        },
    ];
    for test_case in test_cases {
        runtime().block_on(async {
            let directory = tempfile::tempdir().expect("directory");
            let store = unread_store(&directory).await;
            let location = Uuid::now_v7();
            set_states(location, states(1, 1));
            let changes = tokio::sync::broadcast::channel(16).0;
            let (cache, task) = start_node_states::<SetStates>(&store, &changes);
            let task = tokio::spawn(task);
            let scope = (location, "development");
            let watch = test_case.watched.then(|| watch_target(&cache, scope));
            current_view(&cache, scope, None).await.expect("first view");
            let entry = target_cache(&cache, scope);
            let (dirty, scheduled) = test_case.pending;
            entry.dirty.store(dirty, Ordering::SeqCst);
            entry.scheduled.store(scheduled, Ordering::SeqCst);
            let mut updates = cache.updates.subscribe();
            changes
                .send(ChangeMessage::Changed {
                    location_id: location,
                    target_hash: sha256_hex(b"development"),
                    topic: ChangeTopic::NodeStatus,
                })
                .expect("signal");
            let refreshed = tokio::time::timeout(Duration::from_secs(2), updates.recv())
                .await
                .is_ok();
            let held = cache
                .targets
                .lock()
                .expect("targets")
                .contains_key(&(location, "development".to_owned()));
            assert_eq!(
                (held, refreshed),
                test_case.expected_held_and_refreshed,
                "{}",
                test_case.description
            );
            drop(watch);
            task.abort();
        });
    }
}
