//! Queue the verified object reference. Only a successful compile gets a generation.
use crate::snapshots::models::{Source, Target};
use crate::store::errors::ControlError;
use crate::store::main::{query::query, write::write};
use crate::store::models::{ControlStore, Parameter};
use uuid::Uuid;

pub async fn queue_publication(
    store: &ControlStore,
    (target, name): (&Target, &str),
    source: &Source,
    (approval, published_by): (Option<Uuid>, Option<Uuid>),
) -> Result<Uuid, ControlError> {
    let mut args = target.key(name)?;
    let id = Uuid::now_v7();
    args.push(Parameter::Id(id));
    args.push(Parameter::Json(
        serde_json::to_value(source).map_err(|e| ControlError::Invalid(e.to_string()))?,
    ));
    write(store, |tx| async move {
        args.push(Parameter::Time(tx.now));
        args.push(Parameter::OptionalId(published_by));
        let (tx, inserted) = query(tx,
            "INSERT INTO {prefix}publications(location_id,target,name,snapshot_id,source,requested_at,published_by) \
             SELECT $1,$2,$3,$4,$5,$6,$7 WHERE NOT EXISTS (SELECT 1 FROM {prefix}publications \
             WHERE location_id=$1 AND target=$2 AND name=$3 AND retired_at IS NOT NULL AND cleaned_at IS NULL) \
             RETURNING snapshot_id", args).await?;
        if inserted.is_empty() {
            return Err(ControlError::Invalid("Snapshot cleanup in progress. Retry publication after cleanup finishes.".into()));
        }
        let Some(flow)=approval else {return Ok((tx,id));};
        let now=tx.now;
        let (tx,rows)=query(tx,"UPDATE {prefix}publication_approvals SET snapshot_id=$1 WHERE flow_id=$2 AND approved_by IS NOT NULL AND snapshot_id IS NULL AND expires_at>$3 RETURNING flow_id",vec![Parameter::Id(id),Parameter::Id(flow),Parameter::Time(now)]).await?;
        if rows.is_empty(){return Err(ControlError::Invalid("Confirmation expired or already used, nothing was changed".into()));}
        Ok((tx,id))
    }).await
}
