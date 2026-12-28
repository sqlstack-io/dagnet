//! Queue the verified object reference. Only a successful compile gets a generation.
use crate::snapshots::models::{Source, Target};
use crate::store::errors::ControlError;

use crate::store::models::ControlStore;
use uuid::Uuid;

pub async fn request_publication(
    store: &ControlStore,
    target: &Target,
    name: &str,
    source: &Source,
) -> Result<Uuid, ControlError> {
    crate::snapshots::main::queue_publication::queue_publication(
        store,
        (target, name),
        source,
        (None, None),
    )
    .await
}
