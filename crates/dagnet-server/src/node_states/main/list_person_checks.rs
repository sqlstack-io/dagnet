//! The check list as served over HTTP.

use crate::api::models::{CachedJson, DefaultRole};
use crate::node_states::main::read_person_check_list::read_person_check_list;
use crate::node_states::models::NodeStateCache;
use crate::node_states::types::CheckHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use uuid::Uuid;

/// Authorize every request, including reads of an unchanged list.
pub async fn list_person_checks<A: AccessAction + Send + Sync, H: CheckHost>(
    cache: &NodeStateCache<H>,
    credentials: (&AuditContext, Uuid),
    scope: (Uuid, &str),
    default_role: DefaultRole,
) -> Result<CachedJson, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    Ok(
        read_person_check_list::<A, H>(cache, credentials, scope, default_role)
            .await?
            .json,
    )
}
