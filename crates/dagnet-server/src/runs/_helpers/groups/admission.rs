use crate::runs::models::LimitWaiter;
use crate::runs::types::{RunHost, RunRequestFields};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use std::collections::BTreeSet;
use uuid::Uuid;
/// The request a group is admitted with: its own and every child's job concurrency limits, each at the largest amount.
pub(crate) fn admitted<'a, R: RunRequestFields + 'a>(
    request: &R,
    children: impl IntoIterator<Item = &'a R>,
) -> R {
    let mut admitted = request.clone();
    for child in children {
        for (job_concurrency_limit, slots) in child.job_concurrency_limits() {
            let held = admitted
                .job_concurrency_limits_mut()
                .entry(job_concurrency_limit.clone())
                .or_insert(*slots);
            held.amount = held.amount.max(slots.amount);
        }
    }
    admitted
}

/// Queued top-level runs in dispatchable scopes, with the limits each will take. A run whose stored record doesn't decode waits for nothing and holds no one back: claiming fails it, and the queue view names it.
pub(crate) async fn limit_waiters<H: RunHost>(
    transaction: ControlTransaction,
    eligible: Option<&BTreeSet<(Uuid, String)>>,
) -> Result<(ControlTransaction, Vec<LimitWaiter>), ControlError> {
    crate::runs::main::queue::limit_waiters::limit_waiters::<H::Request>(
        transaction,
        eligible,
        H::database_files,
    )
    .await
}
