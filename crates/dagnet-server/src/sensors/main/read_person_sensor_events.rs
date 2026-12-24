//! The events a sensor's condition matches, for trying the sensor, by a person who may list the target.

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::declarations::types::PublishedReadHost;
use crate::scheduler::models::SensorEventChoice;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// The chosen events of the published sensor, or why there are none to choose; for a person who may list the target.
pub async fn read_person_sensor_events<A, H: PublishedReadHost>(
    store: &ControlStore,
    (context, credentials): (&AuditContext, Uuid),
    ((location_id, target), (name, choice)): ((Uuid, &str), (&str, &SensorEventChoice)),
    (default_role, origin): (DefaultRole, Option<&str>),
) -> Result<Result<H::Trial, String>, ControlError>
where
    A: dagnet_auth::access::types::AccessAction + Send + Sync,
    DefaultRole: dagnet_auth::access::types::AmbientGrant<A>,
{
    listing_read::<A, _, _>(
        store,
        ((context, credentials), default_role),
        (location_id, target),
        |transaction, _| {
            H::sensor_trial(transaction, (location_id, target), (name, choice), origin)
        },
    )
    .await
}
