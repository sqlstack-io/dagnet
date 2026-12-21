//! Hand an uploaded bundle to its location without changing the currently runnable snapshot.

use crate::publication::models::{Source, Target};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};
use uuid::Uuid;

pub async fn request_publication(
    store: &ControlStore,
    target: &Target,
    name: &str,
    source: &Source,
) -> Result<Uuid, ControlError> {
    let id = Uuid::now_v7();
    let mut args = target.key(name)?;
    args.push(Parameter::Text(id.to_string()));
    args.push(Parameter::Text(
        serde_json::to_string(source).map_err(|e| ControlError::Invalid(e.to_string()))?,
    ));
    write(store, |tx| async move {
        args.push(Parameter::Integer(tx.now.timestamp_millis()));
        let (tx,_) = query(tx,"INSERT INTO {prefix}publications(location_id,target,name,snapshot_id,source,requested_ms) VALUES($1,$2,$3,$4,$5,$6)",args).await?;
        Ok((tx,id))
    }).await
}
