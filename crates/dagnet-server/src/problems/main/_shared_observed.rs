//! A target's observations as its health is read: the location's reports and the host's derived ones, newest first.

use uuid::Uuid;

use crate::location_health::main::recent_health::recent_health;
use crate::problems::types::{Observed, ProblemHost};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// The location's reports and check-ins for `scope`'s target with the host's derived observations, newest first.
pub(in crate::problems) async fn shared_observed<H: ProblemHost>(
    transaction: ControlTransaction,
    scope: (Uuid, &str),
    mut held: tokio::sync::MutexGuard<'_, Option<crate::problems::types::RecentReports<H::Report>>>,
) -> Result<Observed<H::Report>, ControlError> {
    let day = transaction.now.date_naive();
    let (transaction, mut observations) = match &*held {
        Some((date, rows)) if *date == day => (transaction, rows.clone()),
        _ => {
            let (transaction, rows) =
                recent_health::<H::Report>(transaction, scope.0, Some(scope.1)).await?;
            *held = Some((day, rows.clone()));
            (transaction, rows)
        }
    };
    drop(held);
    let (transaction, derived) = H::derived_observations(transaction, scope).await?;
    observations.extend(derived);
    observations.sort_by_key(|observation| std::cmp::Reverse(observation.received_at));
    Ok((transaction, observations))
}
