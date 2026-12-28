use crate::task_process::constants::TASK_PROCESS_SILENCE_LIMIT;
use crate::task_process::models::RunObservation;
use chrono::TimeDelta;
use std::time::{Duration, Instant};
impl RunObservation {
    pub fn stop_reason(&self, relaunched_at: Option<Instant>) -> Option<&'static str> {
        if self.force_cancel_requested {
            return Some("a forced cancellation was requested");
        }
        if self.cancel_requested_at.is_some() {
            return Some("a cancellation was requested");
        }
        let now = self.observed_at;
        if !self.status.past_launch()
            && self
                .last_heartbeat_at
                .is_none_or(|last| now - last > TimeDelta::minutes(2))
            && relaunched_at.map_or_else(
                || {
                    self.claimed_at
                        .max(self.launch_interrupted_at)
                        .is_some_and(|at| now - at > TimeDelta::minutes(2))
                },
                |at| at.elapsed() > Duration::from_secs(120),
            )
        {
            return Some("the run did not start and no heartbeat arrived for 120 seconds");
        }
        if self.last_heartbeat_at.is_some_and(|last| {
            (now - last)
                .to_std()
                .is_ok_and(|age| age > TASK_PROCESS_SILENCE_LIMIT)
        }) && relaunched_at.is_none_or(|at| at.elapsed() > TASK_PROCESS_SILENCE_LIMIT)
        {
            return Some("the task process exceeded the heartbeat silence limit");
        }
        None
    }
}
