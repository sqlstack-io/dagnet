use crate::calendars::main::poll_calendar_request::poll_calendar_request;
use dagnet_store::snapshots::main::default_source::default_source;
use dagnet_store::store::{errors::ControlError, models::ControlStore};
use serde_json::{Value, json};
use uuid::Uuid;

/// Standalone locations also need the checkout pinned to this generation.
pub async fn poll_calendar(
    store: &ControlStore,
    (location, target): (Uuid, &str),
    session: Uuid,
) -> Result<Option<Value>, ControlError> {
    let Some(request) = poll_calendar_request(store, (location, target), session).await? else {
        return Ok(None);
    };
    let source = default_source(store, (location, target, request.snapshot_id)).await?;
    Ok(Some(json!({"request":request,"source":source})))
}
