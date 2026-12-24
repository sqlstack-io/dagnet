//! This server's pool-cap warning among a target's observations.

use crate::declarations::models::JobRecord;
use crate::location_health::main::pool_cap_observation::pool_cap_observation;
use crate::location_health::main::pool_cap_warnings::pool_cap_warnings;
use crate::location_health::models::Observation;
use crate::platform::models::SnapshotRecord;
use crate::problems::types::ProblemHost;

/// `observations` with this server's pool-cap warning on `snapshot`, newest first.
pub(crate) fn with_pool_caps<H: ProblemHost>(
    mut observations: Vec<Observation<H::Report>>,
    snapshot: Option<SnapshotRecord>,
    jobs: &[JobRecord<H::ShownWork>],
) -> Vec<Observation<H::Report>> {
    if let Some(warning) = snapshot
        .and_then(|snapshot| pool_cap_observation::<H::Report>(&snapshot, pool_cap_warnings(jobs)))
    {
        observations.push(warning);
        observations.sort_by_key(|observation| std::cmp::Reverse(observation.received_at));
    }
    observations
}
