//! Limit cleanup to the remaining time before a silent task process loses its claims.
use crate::task_process::constants::{MAX_CONTROL_GRACE, MIN_LOST_CONTROL_GRACE};
/// The most grace a task process that lost its server `silent_for` after its last heartbeat gives its Python steps, so they stop before the server's silence limit releases the run's claims; never under `MIN_LOST_CONTROL_GRACE`.
#[must_use]
pub fn lost_control_grace(silent_for: std::time::Duration) -> std::time::Duration {
    MAX_CONTROL_GRACE
        .saturating_sub(silent_for)
        .max(MIN_LOST_CONTROL_GRACE)
}
