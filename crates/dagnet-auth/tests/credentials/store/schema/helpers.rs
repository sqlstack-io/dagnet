use std::path::Path;

use crate::store_helpers::open_store;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;

use crate::store_helpers::run;
use dagnet_store::store::models::{Parameter, TransactionMode};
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
