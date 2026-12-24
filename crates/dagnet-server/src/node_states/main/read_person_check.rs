//! Live view permission over the whole target and one check's results, newest first.

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::node_states::types::CheckHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

pub async fn read_person_check<A: AccessAction + Send + Sync, H: CheckHost>(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (location_id, target, binding_key): (Uuid, &str, &str),
    (limit, default_role): (u32, DefaultRole),
) -> Result<Vec<H::CheckResult>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    listing_read::<A, _, _>(
        store,
        (credentials, default_role),
        (location_id, target),
        |transaction, _| {
            H::check_history(
                transaction,
                (location_id, target, binding_key),
                limit.min(1000),
            )
        },
    )
    .await
}
