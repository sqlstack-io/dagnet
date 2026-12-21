//! Poll one publication, even after another publisher advances the same name.

use crate::publication::models::Target;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::read_records::read_records;
use dagnet_store::store::models::{ControlStore, Parameter};
use dagnet_store::store::types::Row;
use uuid::Uuid;

pub async fn publication_status(
    store: &ControlStore,
    target: &Target,
    name: &str,
    id: Uuid,
) -> Result<Option<Row>, ControlError> {
    let mut args = target.key(name)?;
    args.push(Parameter::Text(id.to_string()));
    let mut rows = read_records(store,
        "SELECT generation,error FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND name=$3 AND snapshot_id=$4",args).await?;
    Ok(rows.pop())
}
