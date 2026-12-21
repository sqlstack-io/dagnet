//! Resolve the pinned source and compiled declarations together.

use crate::publication::models::Target;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{begin::begin, commit::commit, query::query};
use dagnet_store::store::models::{ControlStore, TransactionMode};
use dagnet_store::store::types::Row;

pub async fn current_generation(
    store: &ControlStore,
    target: &Target,
    name: &str,
) -> Result<Option<Row>, ControlError> {
    let args = target.key(name)?;
    let tx = begin(store, TransactionMode::Read).await?;
    let (tx, mut rows) = query(tx,"SELECT p.snapshot_id,p.generation,p.source,p.compiled FROM {prefix}current_snapshots c \
        JOIN {prefix}publications p USING(snapshot_id) WHERE c.location_id=$1 AND c.target=$2 AND c.name=$3",args).await?;
    commit(tx).await?;
    Ok(rows.pop())
}
