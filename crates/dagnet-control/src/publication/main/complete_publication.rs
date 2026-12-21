//! Serialize generation allocation and pointer replacement in the same writer transaction.

use crate::publication::models::Target;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};
use serde_json::Value;
use uuid::Uuid;

pub async fn complete_publication(
    store: &ControlStore,
    target: &Target,
    (name, id): (&str, Uuid),
    result: Result<&Value, &str>,
) -> Result<Option<i64>, ControlError> {
    let mut args = target.key(name)?;
    args.push(Parameter::Text(id.to_string()));
    let (success, value) = match result {
        Ok(plan) => (true, plan.to_string()),
        Err(error) => (false, error.to_owned()),
    };
    write(store, |tx| async move {
        let now = tx.now.timestamp_millis();
        args.push(Parameter::Integer(now));
        args.push(Parameter::Text(value));
        let sql = if success {
            "UPDATE {prefix}publications SET completed_ms=$5,compiled=$6, generation=(\
                SELECT COALESCE(MAX(generation),0)+1 FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND name=$3) \
             WHERE location_id=$1 AND target=$2 AND name=$3 AND snapshot_id=$4 AND completed_ms IS NULL RETURNING generation"
        } else {
            "UPDATE {prefix}publications SET completed_ms=$5,error=$6 WHERE location_id=$1 AND target=$2 AND name=$3 AND snapshot_id=$4 AND completed_ms IS NULL RETURNING generation"
        };
        let (tx,rows) = query(tx,sql,args).await?;
        let row = rows.first().ok_or(ControlError::StaleGeneration)?;
        let Some(generation) = row["generation"].as_i64() else {return Ok((tx,None));};
        let mut pointer = target.key(name)?;
        pointer.extend([Parameter::Text(id.to_string()),Parameter::Integer(now)]);
        let (tx,_) = query(tx,"INSERT INTO {prefix}current_snapshots(location_id,target,name,snapshot_id,last_used_ms) VALUES($1,$2,$3,$4,$5) \
            ON CONFLICT(location_id,target,name) DO UPDATE SET snapshot_id=excluded.snapshot_id,last_used_ms=excluded.last_used_ms",pointer).await?;
        Ok((tx,Some(generation)))
    }).await
}
