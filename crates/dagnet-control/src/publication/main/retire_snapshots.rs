//! Detach expired names and queue only bundles with no live references, across all targets.

use crate::publication::models::Target;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};
use dagnet_store::store::types::Row;
use std::num::NonZeroU32;

pub async fn retire_snapshots(
    store: &ControlStore,
    target: &Target,
    days: NonZeroU32,
) -> Result<Vec<Row>, ControlError> {
    write(store, |tx| async move {
        let now = tx.now.timestamp_millis();
        let cutoff = now - i64::from(days.get()) * 86_400_000;
        let scope = || vec![Parameter::Text(target.location_id.to_string()),Parameter::Text(target.target.clone())];
        let mut args = scope();
        args.extend([Parameter::Integer(cutoff), Parameter::Integer(now)]);
        let (tx, _) = query(tx,
            "UPDATE {prefix}publications SET retired_ms=$4, compiled=NULL \
             WHERE location_id=$1 AND target=$2 AND name<>'default' AND retired_ms IS NULL \
             AND name NOT IN (SELECT name FROM {prefix}current_snapshots WHERE location_id=$1 AND target=$2 AND last_used_ms>$3) \
             AND name NOT IN (SELECT name FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND retired_ms IS NULL \
                              AND (completed_ms IS NULL OR completed_ms>$3))",args).await?;
        let (tx, retired) = query(tx,
            "DELETE FROM {prefix}current_snapshots WHERE location_id=$1 AND target=$2 AND name<>'default' \
             AND snapshot_id IN (SELECT snapshot_id FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND retired_ms IS NOT NULL) \
             RETURNING name,snapshot_id",scope()).await?;
        let mut queued = scope();
        queued.push(Parameter::Integer(now));
        let (tx,_) = query(tx,
            "INSERT INTO {prefix}bundle_cleanup(bundle_uri,location_id,target,source) \
             SELECT bundle_uri,location_id,target,source FROM {prefix}publications p \
             WHERE location_id=$1 AND target=$2 AND retired_ms=$3 \
             AND NOT EXISTS (SELECT 1 FROM {prefix}publications live WHERE live.bundle_uri=p.bundle_uri AND live.retired_ms IS NULL) \
             ON CONFLICT(bundle_uri) DO NOTHING",queued).await?;
        Ok((tx,retired))
    }).await
}
