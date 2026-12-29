//! A person lists the current nodes with view on all of them, without their states, served from the held view and tagged with its snapshot.

use uuid::Uuid;

use crate::api::models::{CachedJson, DefaultRole};
use crate::node_states::_helpers::authorized::authorized_view;
use crate::node_states::_helpers::bodies::nodes_json;
use crate::node_states::models::NodeStateCache;
use crate::node_states::types::NodeStateHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;

pub async fn list_person_catalog_nodes<A: AccessAction + Send + Sync, H: NodeStateHost>(
    cache: &NodeStateCache<H>,
    credentials: (&AuditContext, Uuid),
    scope: (Uuid, &str),
    default_role: DefaultRole,
) -> Result<CachedJson, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let (view, _hold) = authorized_view::<A, H>(cache, credentials, scope, default_role).await?;
    nodes_json(&view).await
}
