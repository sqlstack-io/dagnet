//! People read a target's health only with view on every current node, like its listings; the server decides its verdict, and the host adds its own facts.

use uuid::Uuid;

use crate::acknowledgements::types::AcknowledgementHost;
use crate::api::models::DefaultRole;
use crate::declarations::models::ServerJobConcurrencyCaps;
use crate::problems::types::{ProblemHost, TargetHealth};
use dagnet_auth::access::types::AmbientGrant;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// The target's state and its newest observations for this target only, newest first, with this server's job concurrency cap warning on the current snapshot.
pub async fn read_person_location_health<A: AcknowledgementHost, H: ProblemHost>(
    store: &ControlStore,
    (host, credentials): (&H, (&AuditContext, Uuid)),
    (location_id, target): (Uuid, &str),
    (default_role, caps): (DefaultRole, &ServerJobConcurrencyCaps),
) -> Result<TargetHealth<H>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    super::shared_read_person_location_health::shared_read_person_location_health::<A, H>(
        (store, Default::default()),
        (host, credentials),
        (location_id, target),
        (default_role, caps),
    )
    .await
}
