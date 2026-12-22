use crate::credentials::main::service_keys::check_key::check_key;
use crate::credentials::models::ServiceKeyCheck;
use chrono::{DateTime, Utc};
use dagnet_store::store::{errors::ControlError, models::ControlStore};
/// What `key` is at `now`: a working key, a known key refused and why, or no key the store knows.
pub async fn authenticate_service_key(
    store: &ControlStore,
    key: &str,
    now: DateTime<Utc>,
) -> Result<ServiceKeyCheck, ControlError> {
    check_key(store, key, now, None).await
}
