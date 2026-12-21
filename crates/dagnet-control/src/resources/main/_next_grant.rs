//! A busy compatible worker drains for the oldest request that can use it.

use crate::resources::_helpers::placement::place;
use crate::resources::models::{Grant, ResourceUnit, TaskRequest};

/// Skip requests for other hardware, never bypass an older compatible request.
pub(in crate::resources) fn next_grant(
    units: &[ResourceUnit],
    active: &[Grant],
    queue: &[TaskRequest],
) -> Option<(usize, Vec<Grant>)> {
    let index = queue
        .iter()
        .position(|task| place(units, &[], task, true).is_some())?;
    place(units, active, &queue[index], false).map(|grants| (index, grants))
}
