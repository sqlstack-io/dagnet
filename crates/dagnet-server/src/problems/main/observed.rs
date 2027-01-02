//! A target's observations as its health is read: the location's reports and the host's derived ones, newest first.

use uuid::Uuid;

use crate::problems::types::{Observed, ProblemHost};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// The location's reports and check-ins for `scope`'s target with the host's derived observations, newest first.
pub async fn observed<H: ProblemHost>(
    transaction: ControlTransaction,
    scope: (Uuid, &str),
) -> Result<Observed<H::Report>, ControlError> {
    super::_shared_observed::shared_observed::<H>(
        transaction,
        scope,
        tokio::sync::Mutex::new(None).lock().await,
    )
    .await
}
