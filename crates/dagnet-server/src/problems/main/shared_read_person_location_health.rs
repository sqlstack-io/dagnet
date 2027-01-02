//! People read a target's health only with view on every current node, like its listings; the server decides its verdict, and the host adds its own facts.

use uuid::Uuid;

use crate::access::main::authorize_listing::authorize_listing;
use crate::acknowledgements::types::AcknowledgementHost;
use crate::api::models::DefaultRole;
use crate::declarations::main::current_jobs::current_jobs;
use crate::declarations::models::ServerJobConcurrencyCaps;
use crate::location_health::main::failed_deploy::failed_deploy;
use crate::location_health::main::release_refusal::release_refusal;
use crate::problems::_helpers::job_concurrency_caps::with_job_concurrency_caps;
use crate::problems::_helpers::verdict::verdict;
use crate::problems::models::PersonLocationHealth;
use crate::problems::types::{ProblemHost, TargetHealth};
use crate::snapshots::main::read_current_record::read_current_record;
use dagnet_auth::access::types::AmbientGrant;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

/// The target's state and its newest observations for this target only, newest first, with this server's job concurrency cap warning on the current snapshot.
pub(crate) async fn shared_read_person_location_health<A: AcknowledgementHost, H: ProblemHost>(
    (store, slot): (
        &ControlStore,
        crate::changes::types::ReadSlot<crate::problems::types::RecentReports<H::Report>>,
    ),
    (host, credentials): (&H, (&AuditContext, Uuid)),
    (location_id, target): (Uuid, &str),
    (default_role, caps): (DefaultRole, &ServerJobConcurrencyCaps),
) -> Result<TargetHealth<H>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let held = slot.lock().await;
    let scope = (location_id, target);
    let (transaction, _) = authorize_listing::<A>(
        begin(store, TransactionMode::Read).await?,
        credentials,
        scope,
        default_role,
    )
    .await?;
    let now = transaction.now;
    let (transaction, observations) =
        crate::problems::main::_shared_observed::shared_observed::<H>(transaction, scope, held)
            .await?;
    let state = H::state(&observations, (target, now));
    let (transaction, snapshot) = read_current_record(transaction, scope).await?;
    let published_at = snapshot.as_ref().map(|snapshot| snapshot.published_at);
    let (transaction, (health, verdict)) = verdict::<A, H>(
        transaction,
        host,
        ((scope, &observations, published_at), state),
    )
    .await?;
    let (transaction, release_refusal) = release_refusal(transaction, scope).await?;
    let (transaction, jobs) = current_jobs::<H>(transaction, scope, caps).await?;
    commit(transaction).await?;
    let failed_deploy = failed_deploy(&observations, published_at);
    let observations = with_job_concurrency_caps::<H>(observations, snapshot, &jobs);
    Ok(PersonLocationHealth {
        state,
        verdict,
        host: health,
        observations,
        release_refusal,
        failed_deploy,
    })
}
