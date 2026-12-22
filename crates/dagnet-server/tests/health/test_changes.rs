use crate::store_helpers::{HOST, run};
use crate::test_types::ChangeTestCase;
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_server::changes::main::resolve_changes::resolve_changes;
use dagnet_server::changes::models::{Change, ChangeTopic};
use dagnet_server::changes::types::ChangeMessage;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::open_store_with::open_store_with;
use dagnet_store::store::main::subscribe_changes::subscribe_changes;
use dagnet_store::store::models::{StoreHost, TransactionMode};
use uuid::Uuid;

#[test]
fn given_overlapping_changes_when_committed_then_subscribers_receive_each_scoped_topic_once() {
    let test_cases = [ChangeTestCase {
        description: "a snapshot already invalidates node status",
        target: "orders",
        expected_topics: vec![ChangeTopic::Snapshot, ChangeTopic::NodeStatus],
    }];
    for test_case in test_cases {
        run(async {
            let dir = tempfile::tempdir().expect("directory");
            let path = dir.path().join("control.sqlite3");
            let store = open_store_with(
                path.to_str().expect("path"),
                StoreHost {
                    resolve: resolve_changes,
                    ..HOST
                },
            )
            .await
            .expect("store");
            let (sender, _) = subscribe_changes::<ChangeMessage>(&store)
                .await
                .expect("subscribe");
            let mut receiver = sender.subscribe();
            let location_id = Uuid::now_v7();
            let mut transaction = begin(&store, TransactionMode::Write).await.expect("begin");
            transaction
                .changes
                .insert(Change::NodeStatus(location_id, test_case.target.into()));
            transaction
                .changes
                .insert(Change::Snapshot(location_id, test_case.target.into()));
            transaction.changes.insert(Change::Credentials);
            assert!(receiver.is_empty(), "{}", test_case.description);
            commit(transaction).await.expect("commit");
            assert_eq!(receiver.len(), test_case.expected_topics.len() + 1);
            for topic in test_case.expected_topics {
                assert_eq!(
                    receiver.try_recv().expect("change"),
                    ChangeMessage::Changed {
                        location_id,
                        target_hash: sha256_hex(test_case.target.as_bytes()),
                        topic,
                    },
                    "{}",
                    test_case.description
                );
            }
            assert_eq!(
                receiver.try_recv().expect("credentials"),
                ChangeMessage::CredentialsChanged
            );
            assert!(receiver.is_empty(), "{}", test_case.description);
        });
    }
}
