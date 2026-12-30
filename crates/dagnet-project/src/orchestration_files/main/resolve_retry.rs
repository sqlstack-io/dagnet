//! Resolve a node override or the defaults of the jobs selecting that node.

use crate::orchestration_files::types::{JobRetry, RetryResolution};

/// Prefer an explicit policy (even one attempt), otherwise report conflicts against the first job.
pub fn resolve_retry<'a, T: Copy + PartialEq>(
    node: Option<T>,
    jobs: impl IntoIterator<Item = JobRetry<'a, T>>,
    enabled: bool,
) -> RetryResolution<'a, T> {
    if node.is_some() || !enabled {
        return Ok(node.map(|value| (None, value)));
    }
    let mut jobs = jobs.into_iter();
    let Some(first) = jobs.next() else {
        return Ok(None);
    };
    let conflicts: Vec<_> = jobs
        .filter(|job| job.1 != first.1)
        .map(|job| (first, job))
        .collect();
    if conflicts.is_empty() {
        Ok(Some((Some(first.0), first.1)))
    } else {
        Err(conflicts)
    }
}
