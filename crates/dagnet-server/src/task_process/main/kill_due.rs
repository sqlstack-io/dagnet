//! When a supervisor kills a stopping task process: after its stop wait, once its Python steps' grace is spent, and at the server's cap.

use std::time::Duration;

use crate::task_process::constants::STOP_WAIT;

/// Whether a task process sent SIGTERM `elapsed` ago is killed now: after `STOP_WAIT`, once no step it reported stopping has grace left (`stopping_left`), and at `cap` whatever they reported.
#[must_use]
pub fn kill_due(elapsed: Duration, stopping_left: Duration, cap: Duration) -> bool {
    elapsed >= STOP_WAIT && (stopping_left.is_zero() || elapsed >= cap)
}
