//! A checkout is immutable. A concurrent upload can reuse the object but cannot overwrite it.
use crate::run_output::_helpers::store::objects::output_failed;
use crate::run_output::models::OutputStore;
use axum::body::Bytes;
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_store::store::errors::ControlError;
use object_store::{ObjectStoreExt, PutMode};

use crate::run_output::constants::DIGEST_LENGTH;

pub async fn receive_bundle(
    store: &OutputStore,
    (digest, size): (&str, i64),
    bytes: Option<Bytes>,
) -> Result<Option<(String, String)>, ControlError> {
    let invalid = || ControlError::Invalid("Invalid bundle digest or size".into());
    if size <= 0
        || digest.len() != DIGEST_LENGTH
        || !digest
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(invalid());
    }
    let file = format!("{digest}.tar.zst");
    let key = store.prefix.clone().join("bundles").join(file.clone());
    if let Some(data) = bytes {
        let (hash, data) = tokio::task::spawn_blocking(move || (sha256_hex(&data), data)).await?;
        if hash != digest || i64::try_from(data.len()) != Ok(size) {
            return Err(invalid());
        }
        match store
            .objects
            .put_opts(&key, data.into(), PutMode::Create.into())
            .await
        {
            Ok(_) | Err(object_store::Error::AlreadyExists { .. }) => {}
            Err(error) => return Err(output_failed(error)),
        }
    }
    let meta = match store.objects.head(&key).await {
        Ok(meta) => meta,
        Err(object_store::Error::NotFound { .. }) => return Ok(None),
        Err(error) => return Err(output_failed(error)),
    };
    if i64::try_from(meta.size) != Ok(size) {
        return Err(invalid());
    }
    let uri = format!("{}/bundles/{file}", store.location().trim_end_matches('/'));
    Ok(Some((uri, meta.e_tag.ok_or_else(invalid)?)))
}
