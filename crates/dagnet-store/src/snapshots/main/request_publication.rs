//! Queue the verified object reference. Only a successful compile gets a generation.
use crate::snapshots::models::{Source, Target};
use crate::store::errors::ControlError;
use crate::store::main::{query::query, write::write};
use crate::store::models::{ControlStore, Parameter};
use uuid::Uuid;

pub async fn request_publication(
    store: &ControlStore,
    target: &Target,
    name: &str,
    source: &Source,
) -> Result<Uuid, ControlError> {
    let mut args = target.key(name)?;
    let id = Uuid::now_v7();
    args.push(Parameter::Id(id));
    args.push(Parameter::Json(
        serde_json::to_value(source).map_err(|e| ControlError::Invalid(e.to_string()))?,
    ));
    write(store, |tx| async move {
        args.push(Parameter::Time(tx.now));
        let (tx,_) = query(tx,"INSERT INTO {prefix}publications(location_id,target,name,snapshot_id,source,requested_at) VALUES ($1,$2,$3,$4,$5,$6)",args).await?;
        Ok((tx,id))
    }).await
}
