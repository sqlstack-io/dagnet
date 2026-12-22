//! A location can restart and fetch the same request until it reports a result.

use crate::snapshots::models::Target;
use crate::store::errors::ControlError;
use crate::store::main::read_records::read_records;
use crate::store::models::{ControlStore, Parameter};
use crate::store::types::Row;

pub async fn pending_publication(
    store: &ControlStore,
    target: &Target,
) -> Result<Option<Row>, ControlError> {
    let mut rows = read_records(store,
        "SELECT snapshot_id,name,source FROM {prefix}publications WHERE location_id=$1 AND target=$2 \
        AND completed_at IS NULL AND (name='default' OR $3) ORDER BY requested_at,snapshot_id LIMIT 1",
        vec![Parameter::Id(target.location_id),Parameter::Text(target.target.clone()),Parameter::Boolean(target.allow_named_snapshots)]).await?;
    Ok(rows.pop())
}
