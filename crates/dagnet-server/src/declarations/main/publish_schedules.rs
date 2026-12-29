//! Publish definition projections inside the current-snapshot transaction.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::declarations::models::TriggerDefinition;
use crate::platform::models::SnapshotRecord;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

pub async fn publish_schedules(
    transaction: ControlTransaction,
    snapshot: &SnapshotRecord,
    triggers: BTreeMap<String, TriggerDefinition>,
) -> Result<
    (
        ControlTransaction,
        BTreeMap<Uuid, Vec<chrono::DateTime<chrono::Utc>>>,
    ),
    ControlError,
> {
    crate::declarations::main::publish_calendars::publish_calendars(
        transaction,
        snapshot,
        (triggers, BTreeMap::new()),
    )
    .await
}
