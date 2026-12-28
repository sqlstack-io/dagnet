//! A store's source as configured, from its location and the S3 environment it was opened with, and a live probe of it.

use std::time::Instant;

use crate::run_output::_helpers::store::describe::{probe_problem, store_location};
use crate::run_output::models::{ArtifactStoreSource, OutputStore, StoreLocation};

/// Describes `store`, kept for `target`, and lists one entry under its prefix to tell whether it answers.
pub async fn describe_output_store(target: &str, store: &OutputStore) -> ArtifactStoreSource {
    let StoreLocation {
        kind,
        cloud,
        region,
        bucket,
        prefix,
    } = store_location(store.location.as_str());
    let started: Instant = Instant::now();
    let checked_at: chrono::DateTime<chrono::Utc> = chrono::Utc::now();
    let problem: Option<String> = probe_problem(store).await;
    let check_ms = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);
    #[cfg(unix)]
    let available_bytes = if bucket.is_none() && problem.is_none() {
        let path = prefix.clone();
        let query = tokio::task::spawn_blocking(move || rustix::fs::statvfs(path));
        match tokio::time::timeout(crate::run_output::constants::PROBE_TIMEOUT, query).await {
            Ok(Ok(Ok(stats))) => stats.f_bavail.checked_mul(stats.f_frsize),
            Ok(Ok(Err(_)) | Err(_)) | Err(_) => None,
        }
    } else {
        None
    };
    #[cfg(not(unix))]
    let available_bytes = None;
    ArtifactStoreSource {
        target: target.to_owned(),
        kind: kind.to_owned(),
        cloud,
        region,
        bucket,
        prefix,
        available_bytes,
        reachable: problem.is_none(),
        problem,
        checked_at,
        check_ms,
    }
}
