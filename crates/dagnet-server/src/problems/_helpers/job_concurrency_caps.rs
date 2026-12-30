//! This server's job concurrency cap warning among a target's observations.

use crate::declarations::models::JobRecord;
use crate::location_health::main::job_concurrency_cap_observation::job_concurrency_cap_observation;
use crate::location_health::main::job_concurrency_cap_warnings::job_concurrency_cap_warnings;
use crate::location_health::models::Observation;
use crate::platform::models::SnapshotRecord;
use crate::problems::types::ProblemHost;

/// `observations` with this server's job concurrency cap warning on `snapshot`, newest first.
pub(crate) fn with_job_concurrency_caps<H: ProblemHost>(
    mut observations: Vec<Observation<H::Report>>,
    snapshot: Option<SnapshotRecord>,
    jobs: &[JobRecord<H::ShownWork>],
) -> Vec<Observation<H::Report>> {
    if let Some(warning) = snapshot.and_then(|snapshot| {
        job_concurrency_cap_observation::<H::Report>(&snapshot, job_concurrency_cap_warnings(jobs))
    }) {
        observations.push(warning);
        observations.sort_by_key(|observation| std::cmp::Reverse(observation.received_at));
    }
    observations
}
