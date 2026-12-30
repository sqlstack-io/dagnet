//! A person lists jobs only with view on every current node of the target, like triggers.

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::declarations::_helpers::reads::jobs_in;
use crate::declarations::models::{JobRecord, ServerJobConcurrencyCaps};
use crate::declarations::types::PublishedReadHost;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

pub async fn list_person_jobs<A, H: PublishedReadHost>(
    store: &ControlStore,
    (context, credentials): (&AuditContext, Uuid),
    (location_id, target): (Uuid, &str),
    (default_role, caps): (DefaultRole, &ServerJobConcurrencyCaps),
) -> Result<Vec<JobRecord<H::ShownWork>>, ControlError>
where
    A: dagnet_auth::access::types::AccessAction + Send + Sync,
    DefaultRole: dagnet_auth::access::types::AmbientGrant<A>,
{
    let job_concurrency_caps = caps.on((location_id, target));
    listing_read::<A, _, _>(
        store,
        ((context, credentials), default_role),
        (location_id, target),
        |transaction, _| jobs_in::<H>(transaction, (location_id, target), &job_concurrency_caps),
    )
    .await
}
