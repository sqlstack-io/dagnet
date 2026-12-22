use crate::credentials::_helpers::secrets::new_bearer;
use crate::credentials::constants::{OIDC_FLOW_SECONDS, TOKEN_SECRET_HEX_LENGTH};
use crate::credentials::models::StartedLogin;
use chrono::{DateTime, Duration, SubsecRound, Utc};
use dagnet_store::store::errors::ControlError;
use uuid::Uuid;
pub fn new_exchange(
    client_hash: &str,
    now: DateTime<Utc>,
) -> Result<(Uuid, StartedLogin), ControlError> {
    if client_hash.len() != TOKEN_SECRET_HEX_LENGTH
        || !client_hash.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(ControlError::Invalid("invalid CLI exchange digest".into()));
    }
    let id = Uuid::now_v7();
    let browser_code = new_bearer(id)?;
    let expires_at = (now + Duration::seconds(OIDC_FLOW_SECONDS)).trunc_subsecs(6);
    Ok((
        id,
        StartedLogin {
            browser_code,
            expires_at,
        },
    ))
}
