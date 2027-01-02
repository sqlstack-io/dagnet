//! Metadata reads hold live permission checks and results in the same transaction.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::types::RunReadHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use crate::runs::models::RunListing;
use crate::runs::types::RunsListing;

/// The target's runs, newest first, or its queue, as the person may see them; each row that can't be read is named in the host's log as well as in the listing.
pub async fn list_person_runs<A: AccessAction + Send + Sync, H: RunReadHost>(
    store: &ControlStore,
    (context, principal_id): (&AuditContext, Uuid),
    (location_id, target, listing): (Uuid, &str, RunsListing),
    default_role: DefaultRole,
) -> Result<RunListing<H::Record>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    super::shared_list_person_runs::shared_list_person_runs::<A, H>(
        (store, Default::default()),
        (context, principal_id),
        (location_id, target, listing),
        default_role,
    )
    .await
}
