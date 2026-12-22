use std::collections::BTreeSet;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::location_helpers::create_location;
use crate::store_helpers::migrate_store;
use crate::store_helpers::open_store;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;

const CHILD_STORE_VARIABLE: &str = "DAGNET_TEST_CRASH_STORE";
const ACKNOWLEDGED: &str = "committed ";
use crate::store_helpers::run;
use dagnet_store::store::models::TransactionMode;
/// In a `kill_writer_after` process, commit one location at a time and acknowledge each, forever.
pub(crate) fn write_until_killed_when_spawned() {
    let Ok(path) = std::env::var(CHILD_STORE_VARIABLE) else {
        return;
    };
    run(async {
        let store = open_store(&path).await.expect("open store");
        migrate_store(&store).await.expect("migrate store");
        for index in 0..u64::MAX {
            create_location(&store, &format!("orders-{index}"), "test-admin")
                .await
                .expect("create location");
            println!("{ACKNOWLEDGED}{index}");
        }
    });
}

/// Kill a writer running the current test after `commits` acknowledgements; return them and the WAL bytes.
pub(crate) fn kill_writer_after(path: &Path, commits: usize) -> (BTreeSet<String>, u64) {
    let thread = std::thread::current();
    let name = thread.name().expect("test thread name");
    let mut child = Command::new(std::env::current_exe().expect("test binary"))
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD_STORE_VARIABLE, path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start writer process");
    let acknowledged = BufReader::new(child.stdout.take().expect("writer output"))
        .lines()
        .map(|line| line.expect("writer line"))
        .filter_map(|line| {
            line.strip_prefix(ACKNOWLEDGED)
                .map(|index| format!("orders-{index}"))
        })
        .take(commits)
        .collect();
    child.kill().expect("kill writer");
    child.wait().expect("reap writer");
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    let wal_bytes = std::fs::metadata(wal).map_or(0, |metadata| metadata.len());
    (acknowledged, wal_bytes)
}

/// The location names a reopened store holds.
pub(crate) fn surviving_locations(path: &Path) -> BTreeSet<String> {
    run(async {
        let store = open_store(path.to_str().expect("UTF-8 path"))
            .await
            .expect("reopen store");
        let transaction = begin(&store, TransactionMode::Read)
            .await
            .expect("begin read");
        let (transaction, rows) = query(transaction, "SELECT name FROM dgn_locations", vec![])
            .await
            .expect("read locations");
        commit(transaction).await.expect("finish read");
        rows.into_iter()
            .map(|row| row["name"].as_str().expect("name").to_owned())
            .collect()
    })
}
