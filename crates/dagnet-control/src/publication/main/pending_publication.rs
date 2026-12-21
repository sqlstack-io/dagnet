//! A location can restart and fetch the same request until it reports a result.

use crate::publication::models::Target;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::read_records::read_records;
use dagnet_store::store::models::{ControlStore, Parameter};
use dagnet_store::store::types::Row;

pub async fn pending_publication(
    store: &ControlStore,
    target: &Target,
) -> Result<Option<Row>, ControlError> {
    let mut rows = read_records(store,
        "SELECT snapshot_id,name,source FROM {prefix}publications WHERE location_id=$1 AND target=$2 \
        AND completed_ms IS NULL AND (name='default' OR $3=1) ORDER BY requested_ms,snapshot_id LIMIT 1",
        vec![Parameter::Text(target.location_id.to_string()),Parameter::Text(target.target.clone()),Parameter::Integer(i64::from(target.allow_named_snapshots))]).await?;
    Ok(rows.pop())
}
