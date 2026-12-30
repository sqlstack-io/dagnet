//! Return the once-only worker bearer and the digest to store on its session.

use crate::credentials::_helpers::secrets::new_bearer;
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_store::store::errors::ControlError;
use uuid::Uuid;

pub fn issue_worker_secret(key_id: Uuid) -> Result<(String, String), ControlError> {
    let bearer = new_bearer(key_id)?;
    let digest = sha256_hex(bearer.as_bytes());
    Ok((bearer, digest))
}
