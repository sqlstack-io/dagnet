//! This server's job concurrency cap warnings as one health observation of the current snapshot.

use crate::location_health::models::{JobConcurrencyCapWarning, Observation};
use crate::location_health::types::LocationReport;
use crate::platform::models::SnapshotRecord;

/// The warnings as an observation of `snapshot`, received when it was published; `None` without any.
pub fn job_concurrency_cap_observation<R: LocationReport>(
    snapshot: &SnapshotRecord,
    warnings: Vec<JobConcurrencyCapWarning>,
) -> Option<Observation<R>> {
    if warnings.is_empty() {
        return None;
    }
    Some(Observation {
        received_at: snapshot.published_at,
        report: R::job_concurrency_limit_capped(snapshot, warnings),
    })
}
