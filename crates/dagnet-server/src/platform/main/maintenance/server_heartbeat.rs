//! A server's check-in, which the Locations page's scheduler strip reads as its last check-in.

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;
use uuid::Uuid;

use crate::events::main::observe::observe;
use crate::events::models::PlatformEvent;
use crate::health::main::store_bytes::store_bytes;
use crate::health::models::ServerHealth;

/// Records `server`'s check-in for this 30-second window: its ID, whether it runs the scheduler, its version and the store's size.
pub async fn server_heartbeat(
    transaction: ControlTransaction,
    installation_id: Uuid,
    (server, scheduler): (&ServerHealth, bool),
) -> Result<ControlTransaction, ControlError> {
    let (transaction, store_bytes) = store_bytes(transaction).await?;
    let heartbeat: PlatformEvent<(), ()> = PlatformEvent::Heartbeat {
        replica_id: server.server_id(),
        store_bytes,
        scheduler: Some(scheduler),
        version: Some(server.version.clone()),
    };
    // One check-in per server and window, whatever the store's size when it was taken.
    observe(
        transaction,
        installation_id,
        vec![(heartbeat, Some(server.server_id()), None)],
    )
    .await
}
