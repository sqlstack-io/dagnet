use crate::platform::_helpers::retention::drain_step;
use chrono::{DateTime, Utc};
use dagnet_store::store::{
    errors::ControlError,
    models::{ControlStore, Parameter},
};
/// Deletes one page per writer transaction until a page comes back short, so the lock is never held long.
pub async fn drain(
    store: &ControlStore,
    sql: &str,
    cutoffs: impl Fn(DateTime<Utc>) -> Vec<Parameter>,
) -> Result<(), ControlError> {
    drain_step(store, ("pruning host history", sql), cutoffs).await
}
