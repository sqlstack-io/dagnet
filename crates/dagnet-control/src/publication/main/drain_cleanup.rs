//! Keep failed deletions queued. Serialize each deletion with registration of a new reference.

use crate::publication::models::{Source, Target};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::{query::query, write::write};
use dagnet_store::store::models::{ControlStore, Parameter};

pub async fn drain_cleanup(
    store: &ControlStore,
    target: &Target,
    remove: impl Fn(Source) -> Result<(), ControlError>,
) -> Result<(), ControlError> {
    loop {
        let found = write(store, |tx| async {
            let (tx, rows) = query(tx,
                "DELETE FROM {prefix}bundle_cleanup WHERE bundle_uri=(SELECT bundle_uri FROM {prefix}bundle_cleanup \
                 WHERE location_id=$1 AND target=$2 ORDER BY bundle_uri LIMIT 1) RETURNING source",
                vec![Parameter::Text(target.location_id.to_string()), Parameter::Text(target.target.clone())]).await?;
            if let Some(row) = rows.first() {
                let text = row["source"].as_str().ok_or(ControlError::StaleGeneration)?;
                remove(serde_json::from_str(text).map_err(|e| ControlError::Invalid(e.to_string()))?)?;
            }
            Ok((tx, !rows.is_empty()))
        }).await?;
        if !found {
            return Ok(());
        }
    }
}
