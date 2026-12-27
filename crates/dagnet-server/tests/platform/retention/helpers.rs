//! Retention statements for database plan and writer-budget tests.

use crate::platform::_helpers::retention::event_page;
use crate::platform::constants::{HEARTBEAT_PAGE, SCHEDULER_EVENTS, SERVER_HEARTBEATS};
use dagnet_store::store::models::ControlStore;

/// The heartbeat and scheduler deletes, with their shared production page limit.
pub fn retention_pages(store: &ControlStore) -> ([String; 2], i64) {
    (
        [SERVER_HEARTBEATS, SCHEDULER_EVENTS].map(|policy| event_page(store, policy)),
        HEARTBEAT_PAGE as i64,
    )
}
