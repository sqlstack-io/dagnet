//! The lineage between a run's nodes needs the same view as its node list.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::types::RunReadHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use crate::runs::_helpers::lifecycle::person_run_read::person_run_read;
use crate::runs::models::RunEdgeRecord;

/// `None` when the run is not in this location and target; authorization runs first either way.
pub async fn list_person_run_edges<A: AccessAction + Send + Sync, H: RunReadHost>(
    store: &ControlStore,
    person: (&AuditContext, Uuid),
    run: (Uuid, &str, Uuid),
    default_role: DefaultRole,
) -> Result<Option<Vec<RunEdgeRecord>>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    person_run_read::<A, _, _, _>(store, (person, run), default_role, H::run_edges).await
}
