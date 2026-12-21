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
    args.push(Parameter::Text(source.uri.clone()));
    write(store, |tx| async move {
        args.push(Parameter::Integer(tx.now.timestamp_millis()));
        let (tx,rows) = query(tx,"INSERT INTO {prefix}publications(location_id,target,name,snapshot_id,source,bundle_uri,requested_ms) \
            SELECT $1,$2,$3,$4,$5,$6,$7 WHERE NOT EXISTS (SELECT 1 FROM {prefix}bundle_cleanup WHERE bundle_uri=$6) RETURNING snapshot_id",args).await?;
        if rows.is_empty() {
            return Err(ControlError::Invalid("Snapshot bundle is retiring. Retry publication.".into()));
        }
        Ok((tx,id))
    }).await
}
