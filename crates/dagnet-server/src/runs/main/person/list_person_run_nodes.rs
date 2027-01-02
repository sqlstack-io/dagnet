//! A person sees a run's nodes only with view on every current node; an unknown run is refused alike.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::runs::models::RunNodesRead;
use crate::runs::types::RunReadHost;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

use crate::runs::_helpers::lifecycle::person_run_read::person_run_read;
use crate::runs::main::lifecycle::run_nodes_in::run_nodes_in;

/// Apply the requested window to the authorized node read.
pub async fn list_person_run_nodes<A: AccessAction + Send + Sync, H: RunReadHost>(
    store: &ControlStore,
    person: (&AuditContext, Uuid),
    (location, target, request): (Uuid, &str, impl Into<RunNodesRead>),
    default_role: DefaultRole,
) -> Result<Option<Vec<H::NodeRecord>>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    let RunNodesRead(run_id, page) = request.into();
    person_run_read::<A, _, _, _>(
        store,
        (person, (location, target, run_id)),
        default_role,
        |tx, id| run_nodes_in::<H>(tx, RunNodesRead(id, page)),
    )
    .await
}
