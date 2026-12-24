//! A target's newest release refusal since it last checked in: why it stopped checking in, until it checks in again.

use uuid::Uuid;

use crate::api::constants::RELEASE_REFUSED;
use crate::location_health::models::ReleaseRefusal;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// The newest refusal of `location_id` after the target's newest check-in, or after the location was created when it never checked in.
pub async fn release_refusal(
    transaction: ControlTransaction,
    (location_id, target): (Uuid, &str),
) -> Result<(ControlTransaction, Option<ReleaseRefusal>), ControlError> {
    let (transaction, records) = query_records::<ReleaseRefusal>(
        transaction,
        "SELECT a.occurred_at AS refused_at, a.after_json ->> 'reason' AS reason FROM {prefix}security_audit a \
         WHERE a.action=$1 AND a.scope_json ->> 'location_id'=$2 AND a.occurred_at > COALESCE(\
         (SELECT MAX(i.last_seen_at) FROM {prefix}location_instances i WHERE i.location_id=$3 AND i.target=$4), \
         (SELECT l.created_at FROM {prefix}locations l WHERE l.location_id=$3)) \
         ORDER BY a.occurred_at DESC LIMIT 1",
        vec![
            Parameter::Text(RELEASE_REFUSED.to_owned()),
            Parameter::Text(location_id.to_string()),
            Parameter::Id(location_id),
            Parameter::Text(target.to_owned()),
        ],
    )
    .await?;
    Ok((transaction, records.into_iter().next()))
}
