//! A run's event metadata needs view on every current node, as its node list does; payloads are left to the host.

use uuid::Uuid;

use crate::api::models::DefaultRole;
use crate::evidence::main::run_read::run_read;
use crate::runs::types::{RunEventPage, RunReadHost};
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// Events after the storage cursor, oldest first, at most `limit`, of `types` or of every type when empty; `None` when the run is not in this location and target.
pub async fn read_person_run_events<A: AccessAction + Send + Sync, H: RunReadHost>(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (run, page): ((Uuid, &str, Uuid), RunEventPage<'_>),
    default_role: DefaultRole,
) -> Result<Option<Vec<H::Event>>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    run_read(
        store,
        credentials,
        (run, default_role, None::<A>),
        async |transaction, scope| H::run_events(transaction, scope, page).await,
    )
    .await
}
