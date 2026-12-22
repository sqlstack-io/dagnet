pub(crate) const SENSOR_RESULT_RECHECK_SECONDS: i64 = 1;
/// Pages a count of a paused sensor's events reads at most, so a long stretch of other events can't hold an operator's request.
pub(super) const BACKLOG_PAGES: usize = 100;
/// Pages a person's look at recent events reads back at most.
pub const RECENT_EVENT_PAGES: usize = 10;

pub const RUN_EVENT: &str = "run_event";
pub const MAX_SENSOR_TIMEOUT_SECONDS: u32 = 600;
pub const MAX_SENSOR_RUN_REQUESTS: usize = 100;
pub(crate) const SENSOR_WORK_GRACE_SECONDS: i64 = 300;
