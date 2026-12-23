//! A node's run history needs view on every current node, as each run's node list does; it never includes captured output or error text.

use uuid::Uuid;

use crate::access::main::listing_read::listing_read;
use crate::api::models::DefaultRole;
use crate::runs::models::NodeRunRecord;
use dagnet_auth::access::types::{AccessAction, AmbientGrant};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlStore, Parameter};

/// The runs that built one node in this target, newest first, at most `limit` (capped at 1000); a key no run built returns an empty list.
pub async fn read_person_node_runs<A: AccessAction + Send + Sync>(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (location_id, target, node_key): (Uuid, &str, &str),
    (limit, default_role): (u32, DefaultRole),
) -> Result<Vec<NodeRunRecord>, ControlError>
where
    DefaultRole: AmbientGrant<A>,
{
    listing_read::<A, _, _>(
        store,
        (credentials, default_role),
        (location_id, target),
        |transaction, _| {
            query_records(transaction,
                "SELECT r.run_id, r.job_key, r.queued_at, n.status, n.started_at, n.ended_at, n.rows_affected, n.table_rows, \
                 n.error_code, n.skipped_because_of FROM {prefix}run_nodes n JOIN {prefix}runs r ON r.run_id=n.run_id \
                 WHERE r.location_id=$1 AND r.target=$2 AND n.node_key=$3 AND n.kind='node' \
                 ORDER BY r.queued_at DESC, r.run_id DESC LIMIT $4",
                vec![Parameter::Id(location_id), Parameter::Text(target.into()), Parameter::Text(node_key.into()),
                    Parameter::Integer(i64::from(limit.min(1000)))])
        },
    )
    .await
}
