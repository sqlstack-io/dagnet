//! Only the last retired reference can release the immutable checkout.
use crate::run_output::_helpers::store::objects::output_failed;
use crate::run_output::main::receive_bundle::receive_bundle;
use crate::run_output::models::OutputStore;
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_store::snapshots::main::bundle_guard::bundle_guard;
use dagnet_store::snapshots::models::Source;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::read_records::read_records;
use dagnet_store::store::models::{ControlStore, Parameter};
use object_store::ObjectStoreExt;

/// False asks maintenance to retry when a publisher holds the guard.
pub async fn retire_bundle(
    control: &ControlStore,
    store: &OutputStore,
    source: &Source,
) -> Result<bool, ControlError> {
    let digest = &source.code_hash;
    if let Some(root) = store.local_folder()
        && root.join("bundles").is_symlink()
    {
        return Err(ControlError::Invalid("Linked bundle folder".into()));
    }
    let Some(_guard) = bundle_guard(control, digest, true).await? else {
        return Ok(false);
    };
    let live: Vec<serde_json::Value> = read_records(control,
        "SELECT snapshot_id FROM {prefix}publications WHERE retired_at IS NULL AND source->>'uri'=$1 LIMIT 1",
        vec![Parameter::Text(source.uri.clone())]).await?;
    if !live.is_empty() {
        return Ok(true);
    }
    let Some((uri, etag)) = receive_bundle(store, (digest, source.size), None).await? else {
        return Ok(true);
    };
    let invalid = || ControlError::Invalid("Bundle no longer matches publication".into());
    if uri != source.uri || etag != source.etag {
        return Err(invalid());
    }
    let key = store
        .prefix
        .clone()
        .join("bundles")
        .join(format!("{digest}.tar.zst"));
    let bytes = store
        .objects
        .get(&key)
        .await
        .map_err(output_failed)?
        .bytes()
        .await
        .map_err(output_failed)?;
    if tokio::task::spawn_blocking(move || sha256_hex(&bytes)).await? != *digest {
        return Err(invalid());
    }
    store.objects.delete(&key).await.map_err(output_failed)?;
    Ok(true)
}
