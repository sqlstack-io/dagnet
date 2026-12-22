//! Stage bodies in short writer turns, then check the generation again under the publication lock.

use crate::snapshots::_helpers::generations::stage;
use crate::snapshots::models::StagedSnapshot;
use crate::store::errors::ControlError;
use crate::store::models::{ControlStore, ControlTransaction};
use dagnet_core::snapshot::models::PreparedSnapshot;
use uuid::Uuid;
/// Return the open publication transaction in which the host writes its generation header.
pub async fn stage_snapshot<'a>(
    store: &ControlStore,
    (location_id, target): (Uuid, &'a str),
    generation: i64,
    prepared: &'a PreparedSnapshot,
) -> Result<(ControlTransaction, StagedSnapshot<'a>), ControlError> {
    stage(store, (location_id, target), Some(generation), prepared).await
}
