//! A target's observations as its health is read: the location's reports and the host's derived ones, newest first.

use uuid::Uuid;

use crate::location_health::main::recent_health::recent_health;
use crate::problems::types::{Observed, ProblemHost};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// The location's reports and check-ins for `scope`'s target with the host's derived observations, newest first.
pub async fn observed<H: ProblemHost>(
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
