//! Retention statements for database plan and writer-budget tests.

use crate::platform::_helpers::retention::event_page;
use crate::platform::constants::{HEARTBEAT_PAGE, SCHEDULER_EVENTS, SERVER_HEARTBEATS};
use crate::platform::constants::{LOCATION_INSTANCES, LOCATION_WORK, SENSOR_EVALUATIONS};
use dagnet_store::store::models::ControlStore;

/// The heartbeat and scheduler deletes, with their shared production page limit.
pub fn retention_pages(store: &ControlStore) -> ([String; 2], i64) {
    (
        [SERVER_HEARTBEATS, SCHEDULER_EVENTS].map(|policy| event_page(store, policy)),
        HEARTBEAT_PAGE as i64,
    )
}

/// The work, instance and sensor evaluation deletes in pruning order, with their production limit.
pub fn location_history_pages() -> ([&'static str; 3], i64) {
    (
        [LOCATION_WORK, LOCATION_INSTANCES, SENSOR_EVALUATIONS],
        HEARTBEAT_PAGE as i64,
    )
}
