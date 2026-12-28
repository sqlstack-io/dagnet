//! Node history in the authorized target, narrowed to the selected publication name on hosts with named snapshots.
use crate::runs::models::NodeRunRecord;
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;
pub(crate) async fn node_runs<H: RunHost>(
    transaction: ControlTransaction,
    (location_id, target, node_key): (Uuid, &str, &str),
    limit: u32,
    name: Option<&str>,
) -> Result<(ControlTransaction, Vec<NodeRunRecord>), ControlError> {
    let mut params = vec![
        Parameter::Id(location_id),
        Parameter::Text(target.into()),
        Parameter::Text(node_key.into()),
        Parameter::Integer(i64::from(limit.min(1000))),
    ];
    let (join, filter) = if let Some(name) = name {
        params.push(Parameter::Text(name.into()));
        (
            "LEFT JOIN {prefix}publications p ON p.snapshot_id=r.snapshot_id",
            "AND COALESCE(p.name,'default')=$5",
        )
    } else {
        ("", "")
    };
    let sql = format!(
        "SELECT r.run_id, r.job_key, r.queued_at, n.status, n.started_at, n.ended_at, n.rows_affected, n.table_rows, \
                 n.error_code, n.skipped_because_of FROM {{prefix}}run_nodes n JOIN {{prefix}}runs r ON r.run_id=n.run_id {join} \
                 WHERE r.location_id=$1 AND r.target=$2 AND n.node_key=$3 AND n.kind IN ({kinds}) {filter} \
                 ORDER BY r.queued_at DESC, r.run_id DESC LIMIT $4",
        kinds = H::LISTED_NODE_KINDS
    );
    query_records(transaction, &sql, params).await
}
