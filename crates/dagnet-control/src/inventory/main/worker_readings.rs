//! Read local hosts and only the remote hosts serving the authorized target.

use uuid::Uuid;

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlTransaction, Parameter};

pub async fn worker_readings<T: serde::de::DeserializeOwned>(
    transaction: ControlTransaction,
    (location, target): (Uuid, &str),
    include_offline: bool,
) -> Result<(ControlTransaction, Vec<T>), ControlError> {
    let now = transaction.now;
    query_records(transaction,
        "SELECT s.host_id,CASE WHEN u.kind='cpu' THEN s.enforcement ELSE 'admission' END AS enforcement,\
         s.last_seen_at,s.expires_at,u.unit_id,u.kind,u.capacity_microunits,\
         u.divisible,u.memory_bytes,u.live_free_bytes,u.attributes \
         FROM {prefix}sandbox_worker_sessions s JOIN {prefix}sandbox_worker_units u USING (session_id) \
         WHERE (s.expires_at>$1 OR ($4 AND s.last_seen_at>$5)) AND (s.location_id IS NULL OR (s.location_id=$2 AND s.target=$3)) \
         ORDER BY s.host_id,u.unit_id",
        vec![Parameter::Time(now), Parameter::Id(location), Parameter::Text(target.to_owned()), Parameter::Boolean(include_offline), Parameter::Time(now - chrono::TimeDelta::hours(24))],
    ).await
}
