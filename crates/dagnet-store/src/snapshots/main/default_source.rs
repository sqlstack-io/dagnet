//! Recover the uploaded checkout pinned to a successful default generation.
use crate::snapshots::_helpers::publication::checkout_source;
use crate::snapshots::models::Source;
use crate::store::errors::ControlError;
use crate::store::main::read_records::read_records;
use crate::store::models::{ControlStore, Parameter};
use uuid::Uuid;

pub async fn default_source(
    store: &ControlStore,
    (location, target, snapshot): (Uuid, &str, Uuid),
) -> Result<Option<Source>, ControlError> {
    let mut rows = read_records(store,
        "SELECT source FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND snapshot_id=$3 AND generation IS NOT NULL AND name='default'",
        vec![Parameter::Id(location), Parameter::Text(target.into()), Parameter::Id(snapshot)]).await?;
    rows.pop().map(checkout_source).transpose()
}
