use std::collections::BTreeSet;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::authorization::location_helpers::create_location;
use crate::store_helpers::migrate_store;
use crate::store_helpers::open_store;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;

const CHILD_STORE_VARIABLE: &str = "DAGNET_TEST_CRASH_STORE";
const ACKNOWLEDGED: &str = "committed ";
use crate::store_helpers::run;
use dagnet_store::store::models::{Parameter, TransactionMode};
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

/// Kill a writer running `test` after `commits` acknowledgements; return them and the WAL bytes.
pub(crate) fn kill_writer_after(
    test: &str,
    path: &Path,
    commits: usize,
) -> (BTreeSet<String>, u64) {
    let name = format!(
        "{}::{test}",
        module_path!()
            .split_once("::")
            .expect("crate path")
            .1
            .rsplit_once("::")
            .expect("schema module")
            .0
    );
    let mut child = Command::new(std::env::current_exe().expect("test binary"))
        .args([name.as_str(), "--exact", "--nocapture", "--test-threads=1"])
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

/// Commit `commits` rows of `bytes` each, one transaction at a time with none overlapping; return the WAL bytes.
pub(crate) fn wal_bytes_after_sequential_writes(path: &Path, commits: usize, bytes: usize) -> u64 {
    run(async {
        let store = open_store(path.to_str().expect("UTF-8 path"))
            .await
            .expect("open store");
        let transaction = begin(&store, TransactionMode::Write).await.expect("begin");
        let (transaction, _) = query(transaction, "CREATE TABLE wal_probe (payload TEXT)", vec![])
            .await
            .expect("create probe table");
        commit(transaction).await.expect("commit table");
        for index in 0..commits {
            let transaction = begin(&store, TransactionMode::Write).await.expect("begin");
            let (transaction, _) = query(
                transaction,
                "INSERT INTO wal_probe (payload) VALUES ($1)",
                vec![Parameter::Text(format!("{index:0>bytes$}"))],
            )
            .await
            .expect("write probe row");
            commit(transaction).await.expect("commit probe row");
        }
        let mut wal = path.as_os_str().to_owned();
        wal.push("-wal");
        std::fs::metadata(wal).map_or(0, |metadata| metadata.len())
    })
}

pub(crate) fn concurrent_first_opens((openers, rounds): (usize, usize)) -> Vec<String> {
    run(async {
        let mut failed = Vec::new();
        for _ in 0..rounds {
            let directory = tempfile::tempdir().expect("store directory");
            let path = directory.path().join("control.sqlite3");
            let address = path.to_str().expect("UTF-8 path");
            let opened =
                futures_util::future::join_all((0..openers).map(|_| open_store(address))).await;
            failed.extend(
                opened
                    .into_iter()
                    .filter_map(Result::err)
                    .map(|error| error.to_string()),
            );
        }
        failed
    })
}
