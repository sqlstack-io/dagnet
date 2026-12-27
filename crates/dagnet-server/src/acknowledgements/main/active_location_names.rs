//! Reports omit events at archived locations.
use crate::acknowledgements::models::ActiveLocation;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::ControlTransaction;
use std::collections::BTreeMap;
use uuid::Uuid;

pub async fn active_location_names(
    transaction: ControlTransaction,
) -> Result<(ControlTransaction, BTreeMap<Uuid, String>), ControlError> {
    let (transaction, locations) = query_records::<ActiveLocation>(
        transaction,
        "SELECT location_id, name FROM {prefix}locations WHERE archived_at IS NULL",
        vec![],
    )
    .await?;
    Ok((
        transaction,
        locations
            .into_iter()
            .map(|location| (location.location_id, location.name))
            .collect(),
    ))
}
