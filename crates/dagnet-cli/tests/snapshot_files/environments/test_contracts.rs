use crate::environments::test_types::EnvironmentTestCase;
#[path = "helpers.rs"]
mod helpers;
#[path = "test_types.rs"]
mod test_types;
use crate::environments::helpers::{HOUR, environment, lock};
use dagnet_cli::snapshot_files::main::prune_environments::prune_environments;

#[test]
fn given_environments_when_pruning_then_only_unused_unlocked_ones_go() {
    let test_cases = [
        EnvironmentTestCase {
            description: "used an hour ago",
            used_hours_ago: 1,
            locked: false,
            expected_kept: true,
        },
        EnvironmentTestCase {
            description: "unused for two days",
            used_hours_ago: 48,
            locked: false,
            expected_kept: false,
        },
        EnvironmentTestCase {
            description: "unused for two days while a task process prepares it",
            used_hours_ago: 48,
            locked: true,
            expected_kept: true,
        },
    ];
    for test_case in test_cases {
        let root = tempfile::tempdir().expect("root");
        environment(root.path(), "a1b2", test_case.used_hours_ago);
        std::fs::create_dir(root.path().join(".unfinished-left-over")).expect("left over");
        let lock = lock(&root.path().join("a1b2.lock"), test_case.locked);
        prune_environments(root.path(), HOUR * 24).expect("prune");
        drop(lock);
        assert_eq!(
            root.path().join("a1b2/bin/python").exists(),
            test_case.expected_kept,
            "{}",
            test_case.description
        );
        let left: Vec<String> = std::fs::read_dir(root.path())
            .expect("list")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(".unfinished-"))
            .collect();
        assert!(left.is_empty(), "{}: {left:?}", test_case.description);
    }
}
