//! Each target's runs that retention deleted before its Recall store held them.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::acknowledgements::models::ActiveLocation;
use crate::events::models::PlatformEventKind;
use crate::recall_delivery::models::{RecallLoss, StoredRunLost};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// Each target's lost runs, while the records are kept; an archived location's are dropped.
pub async fn recall_losses(
    transaction: ControlTransaction,
) -> Result<(ControlTransaction, Vec<RecallLoss>), ControlError> {
    let (transaction, lost): (ControlTransaction, Vec<StoredRunLost>) = query_records(
        transaction,
        "SELECT payload FROM {events} WHERE producer='platform' AND event_type=$1 \
         ORDER BY storage_id",
        vec![Parameter::Text(format!(
            "platform_{}",
            PlatformEventKind::RecallRunLost.as_str()
        ))],
    )
    .await?;
    let (transaction, locations) = query(
        transaction,
        "SELECT location_id, name FROM {prefix}locations WHERE archived_at IS NULL",
        vec![],
    )
    .await?;
    let mut names: BTreeMap<Uuid, String> = BTreeMap::new();
    for location in locations {
        let location: ActiveLocation = decode_row(location)?;
        names.insert(location.location_id, location.name);
    }
    let mut losses: BTreeMap<(Uuid, String), RecallLoss> = BTreeMap::new();
    for event in lost {
        let event = event.payload.platform;
        let Some(location_name) = names.get(&event.location_id) else {
            continue;
        };
        let loss = losses
            .entry((event.location_id, event.target.clone()))
            .or_insert_with(|| RecallLoss {
                location_id: event.location_id,
                location_name: location_name.clone(),
                target: event.target,
                runs: 0,
                latest_ended_at: event.ended_at,
            });
        loss.runs += 1;
        loss.latest_ended_at = loss.latest_ended_at.max(event.ended_at);
    }
    Ok((transaction, losses.into_values().collect()))
}
