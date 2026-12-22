//! Poll one publication, even after another publisher advances the same name.

use crate::snapshots::models::Target;
use crate::store::errors::ControlError;
use crate::store::main::read_records::read_records;
use crate::store::models::{ControlStore, Parameter};
use crate::store::types::Row;
use uuid::Uuid;

pub async fn publication_status(
    store: &ControlStore,
    target: &Target,
    name: &str,
    id: Uuid,
) -> Result<Option<Row>, ControlError> {
    let mut args = target.key(name)?;
    args.push(Parameter::Id(id));
    let mut rows = read_records(store,
        "SELECT generation,error FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND name=$3 AND snapshot_id=$4",args).await?;
    Ok(rows.pop())
}
