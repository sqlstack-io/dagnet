//! A target's observations as its health is read: reported and derived, newest first, and this server's pool-cap warning.

use uuid::Uuid;

use crate::declarations::models::JobRecord;
use crate::location_health::main::pool_cap_observation::pool_cap_observation;
use crate::location_health::main::pool_cap_warnings::pool_cap_warnings;
use crate::location_health::main::recent_health::recent_health;
use crate::location_health::models::Observation;
use crate::platform::models::SnapshotRecord;
use crate::problems::types::{Observed, ProblemHost};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// The location's reports and check-ins for `scope`'s target with the host's derived observations, newest first.
pub(crate) async fn observed<H: ProblemHost>(
    transaction: ControlTransaction,
    scope: (Uuid, &str),
) -> Result<Observed<H::Report>, ControlError> {
    let (transaction, mut observations) =
        recent_health::<H::Report>(transaction, scope.0, Some(scope.1)).await?;
    let (transaction, derived) = H::derived_observations(transaction, scope).await?;
    observations.extend(derived);
    observations.sort_by_key(|observation| std::cmp::Reverse(observation.received_at));
    Ok((transaction, observations))
}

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
