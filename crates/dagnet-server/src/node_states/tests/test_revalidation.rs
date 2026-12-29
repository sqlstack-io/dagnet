//! A held view keeps its node-list tag while only states change, pushes just the changed node, and starts over with a full refetch and a new tag once a new snapshot is published.

use serde_json::{Value, json};
use uuid::Uuid;

use crate::node_states::_helpers::bodies::nodes_json;
use crate::node_states::_helpers::views::{current_view, refresh_view, target_cache};
use crate::node_states::main::start_node_states::start_node_states;
use crate::node_states::tests::helpers::{runtime, set_snapshot, set_states, states, unread_store};
use crate::node_states::tests::test_types::{RevalidationTestCase, SetStates};

#[test]
fn given_held_node_states_when_people_revalidate_and_builds_land_then_only_changes_are_pushed_and_snapshots_reset()
 {
    let test_cases = [RevalidationTestCase {
        description: "one node's build lands, then a new snapshot is published",
        nodes: 5,
        expected_versions: [1, 1, 2, 3],
        expected_pushed: [Some(json!({"asset:orders_0002": 2})), None],
    }];
    for test_case in test_cases {
        runtime().block_on(async {
            let directory = tempfile::tempdir().expect("directory");
            let store = unread_store(&directory).await;
            let (location, scope) = (Uuid::now_v7(), "development");
            let (first, second) = (Uuid::now_v7(), Uuid::now_v7());
            set_snapshot(location, first);
            set_states(location, states(test_case.nodes, 1));
            let (cache, _) =
                start_node_states::<SetStates>(&store, &tokio::sync::broadcast::channel(1).0);
            let mut updates = cache.updates.subscribe();
            let entry = target_cache(&cache, (location, scope));
            let (held, _) = current_view(&cache, (location, scope), None)
                .await
                .expect("first view");
            let first_tag = nodes_json(&held).await.expect("node list").etag;
            let unchanged = refresh_view(&cache, (location, scope), (&entry, false))
                .await
                .expect("revalidate");
            let mut built = states(test_case.nodes, 1);
            built.insert("asset:orders_0002".into(), 2);
            set_states(location, built);
            let landed = refresh_view(&cache, (location, scope), (&entry, false))
                .await
                .expect("build lands");
            let landed_tag = nodes_json(&landed).await.expect("node list").etag;
            let pushed: Value =
                serde_json::from_str(&updates.recv().await.expect("update").data).expect("JSON");
            set_snapshot(location, second);
            let (published, _) = current_view(&cache, (location, scope), Some(Some(second)))
                .await
                .expect("new snapshot");
            let published_tag = nodes_json(&published).await.expect("node list").etag;
            let reset: Value =
                serde_json::from_str(&updates.recv().await.expect("update").data).expect("JSON");
            assert_eq!(
                (
                    [held.version, unchanged.version, landed.version, published.version],
                    [first_tag.clone(), landed_tag, published_tag],
                    [
                        pushed.get("states").cloned(),
                        reset.get("states").cloned()
                    ],
                    reset["full"].as_bool(),
                ),
                (
                    test_case.expected_versions,
                    [
                        Some(format!("\"{first}\"")),
                        Some(format!("\"{first}\"")),
                        Some(format!("\"{second}\""))
                    ],
                    test_case.expected_pushed,
                    Some(true),
                ),
                "{}: an unchanged read keeps the view, a build pushes only its node under the same node-list tag, and a new snapshot asks clients to refetch everything under a new tag",
                test_case.description
            );
        });
    }
}
