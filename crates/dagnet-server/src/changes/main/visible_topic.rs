//! The SSE topic name a subscriber hears for a change, or none when its feed doesn't carry it.

use uuid::Uuid;

use crate::changes::models::ChangeTopic;

/// People's feeds carry location health and warehouse syncs, locations' feeds carry queued work, and node states travel as their own `node_status` messages, never as a topic.
#[must_use]
pub fn visible_topic(topic: ChangeTopic, location_id: Uuid, person: bool) -> Option<String> {
    let people_only = matches!(
        topic,
        ChangeTopic::LocationHealth | ChangeTopic::WarehouseSync
    );
    let locations_only = topic == ChangeTopic::LocationWork;
    if (person && locations_only) || (!person && people_only) {
        return None;
    }
    match topic {
        ChangeTopic::Runs => Some("runs".into()),
        ChangeTopic::Run(id) => Some(format!("run:{id}")),
        ChangeTopic::Ticks => Some("ticks".into()),
        ChangeTopic::Snapshot => Some(format!("snapshot:{location_id}")),
        ChangeTopic::LocationHealth => Some(format!("location_health:{location_id}")),
        ChangeTopic::WarehouseSync => Some(format!("warehouse_sync:{location_id}")),
        ChangeTopic::LocationWork => Some("location_work".into()),
        ChangeTopic::NodeStatus => None,
    }
}
