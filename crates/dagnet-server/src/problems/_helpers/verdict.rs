//! A target's verdict: the worst of its state, the host's facts and its other open problems.

use crate::acknowledgements::types::AcknowledgementHost;
use crate::location_health::models::LocationVerdict;
use crate::problems::_helpers::location_problems::location_problems;
use crate::problems::types::{ProblemHost, TargetReading};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// What the host shows of the target, and the verdict over `state`, the host's facts and the target's scoped problems.
pub(crate) async fn verdict<A: AcknowledgementHost, H: ProblemHost>(
    transaction: ControlTransaction,
    host: &H,
    (reading, state): (TargetReading<'_, H::Report>, H::State),
) -> Result<(ControlTransaction, (H::Health, LocationVerdict<H::Fact>)), ControlError> {
    let (scope, _, published_at) = reading;
    let (transaction, (health, host_facts)) = host.target_health(transaction, reading).await?;
    let (transaction, problems) =
        location_problems::<A, H>(transaction, host, (Some(scope), &[])).await?;
    let verdict = LocationVerdict::of(
        std::iter::once(H::fact_of(state, published_at.is_some()))
            .chain(host_facts)
            .chain(problems.facts()),
    );
    Ok((transaction, (health, verdict)))
}
