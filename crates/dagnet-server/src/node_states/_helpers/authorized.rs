//! A person reads a view only after the listing authorization, and only a view of the snapshot that authorization covered.

use std::sync::Arc;

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::node_states::_helpers::views::current_view;
use crate::node_states::models::{NodeStateCache, NodeStatesWatch, TargetView};
use crate::node_states::types::NodeStateHost;
use crate::snapshots::main::read_current_record::read_current_record;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;

pub(crate) async fn authorized_view<A: AccessAction + Send + Sync, H: NodeStateHost>(
    cache: &NodeStateCache<H>,
    credentials: (&AuditContext, Uuid),
    scope: (Uuid, &str),
    default_role: DefaultRole,
) -> Result<(Arc<TargetView<H>>, NodeStatesWatch<H>), ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let snapshot = listing_read::<A, _, _>(
        &cache.store,
        (credentials, default_role),
        scope,
        |transaction, _| read_current_record(transaction, scope),
    )
    .await?;
    current_view(
        cache,
        scope,
        Some(snapshot.map(|snapshot| snapshot.snapshot_id)),
    )
    .await
}
