//! A person reads the providers of the current snapshot with view on every current node, like jobs.

use uuid::Uuid;

use crate::access::main::authorize_listing::authorize_listing;
use crate::api::models::DefaultRole;
use crate::declarations::_helpers::job_detail::Caps;
use crate::declarations::_helpers::reads::{jobs_in, snapshot_providers};
use crate::declarations::constants::PROVIDERS_DOCUMENT;
use crate::declarations::models::ProvidersRead;
use crate::declarations::types::PublishedReadHost;
use crate::snapshots::main::read_current_record::read_current_record;
use crate::snapshots::main::read_snapshot_documents::read_snapshot_documents;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

/// A snapshot without a providers document declares none.
pub async fn read_person_providers<A, H: PublishedReadHost>(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (location_id, target): (Uuid, &str),
    default_role: DefaultRole,
) -> Result<ProvidersRead, ControlError>
where
    A: dagnet_auth::access::types::AccessAction + Send + Sync,
    DefaultRole: dagnet_auth::access::types::AmbientGrant<A>,
{
    let (transaction, _) = authorize_listing::<A>(
        begin(store, TransactionMode::Read).await?,
        credentials,
        (location_id, target),
        default_role,
    )
    .await?;
    let (transaction, snapshot) = read_current_record(transaction, (location_id, target)).await?;
    let Some(snapshot) = snapshot else {
        commit(transaction).await?;
        return Ok(ProvidersRead {
            snapshot_id: None,
            providers: Vec::new(),
        });
    };
    let (transaction, documents) = read_snapshot_documents(
        transaction,
        snapshot.snapshot_id,
        Some(&[PROVIDERS_DOCUMENT]),
    )
    .await?;
    let (transaction, jobs) =
        jobs_in::<H>(transaction, (location_id, target), &Caps::new()).await?;
    commit(transaction).await?;
    Ok(ProvidersRead {
        snapshot_id: Some(snapshot.snapshot_id),
        providers: snapshot_providers(
            documents.get(PROVIDERS_DOCUMENT),
            jobs.iter().map(|j| (&j.job_key, &j.selection)),
        )?,
    })
}
