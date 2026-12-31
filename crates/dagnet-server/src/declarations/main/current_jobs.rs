//! A target's current jobs and groups, with this server's job concurrency caps, inside the caller's transaction.

use uuid::Uuid;

use crate::declarations::_helpers::reads::jobs_in;
use crate::declarations::models::{JobRecord, ServerJobConcurrencyCaps};
use crate::declarations::types::PublishedReadHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// Every job and group the target publishes, by key.
pub async fn current_jobs<H: PublishedReadHost>(
    transaction: ControlTransaction,
    scope: (Uuid, &str),
    caps: &ServerJobConcurrencyCaps,
) -> Result<(ControlTransaction, Vec<JobRecord<H::ShownWork>>), ControlError> {
    jobs_in::<H>(transaction, scope, &caps.on(scope)).await
}
