//! Read local hosts and only the remote hosts serving the authorized target.

use uuid::Uuid;

use crate::inventory::models::Reading;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlTransaction, Parameter};

pub async fn capacity(
    transaction: ControlTransaction,
    (location, target): (Uuid, &str),
) -> Result<(ControlTransaction, Vec<Reading>), ControlError> {
    let now = transaction.now;
    query_records(transaction,
        "SELECT s.host_id,CASE WHEN s.principal_id IS NULL AND u.kind<>'cpu' THEN 'admission' ELSE s.enforcement END AS enforcement,\
         s.last_seen_at,u.unit_id,u.kind,u.capacity_microunits,\
         u.divisible,u.memory_bytes,u.live_free_bytes,u.attributes \
         FROM {prefix}sandbox_worker_sessions s JOIN {prefix}sandbox_worker_units u USING (session_id) \
         WHERE s.expires_at>$1 AND (s.location_id IS NULL OR (s.location_id=$2 AND s.target=$3)) \
         ORDER BY s.host_id,u.unit_id",
        vec![Parameter::Time(now), Parameter::Id(location), Parameter::Text(target.to_owned())],
    ).await
}
