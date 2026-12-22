use crate::crash::{kill_writer_after, surviving_locations, write_until_killed_when_spawned};
use crate::store_helpers::{open_store, run};
use crate::test_types::WalCheckpointTestCase;
use dagnet_server::health::main::wal_checkpoint::wal_checkpoint;
#[test]
fn given_commits_left_in_the_wal_when_maintenance_checkpoints_then_the_wal_is_emptied_and_rows_remain()
 {
    write_until_killed_when_spawned();
    let test_cases = [WalCheckpointTestCase {
        description: "a killed writer's WAL",
        expected_acknowledged: 20,
        expected_wal_bytes: 0,
    }];
    for test_case in test_cases {
        let directory = tempfile::tempdir().expect("checkpoint store directory");
        let path = directory.path().join("control.sqlite3");
        let (acknowledged, left) = kill_writer_after(&path, test_case.expected_acknowledged);

        let wal_bytes = run(async {
            let store = open_store(path.to_str().expect("UTF-8 path"))
                .await
                .expect("open store");
            wal_checkpoint(&store).await.expect("checkpoint");
            std::fs::metadata(directory.path().join("control.sqlite3-wal"))
                .expect("WAL file")
                .len()
        });
        let survived = surviving_locations(&path);

        assert_eq!(
            acknowledged.len(),
            test_case.expected_acknowledged,
            "{}",
            test_case.description
        );
        assert!(left > 0, "{}: the WAL held commits", test_case.description);
        assert_eq!(
            wal_bytes, test_case.expected_wal_bytes,
            "{}",
            test_case.description
        );
        assert!(
            acknowledged.is_subset(&survived),
            "{}: {survived:?} survived",
            test_case.description
        );
    }
}
