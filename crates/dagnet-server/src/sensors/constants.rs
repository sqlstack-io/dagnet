pub(crate) const SENSOR_RESULT_RECHECK_SECONDS: i64 = 1;
/// Pages a count of a paused sensor's events reads at most, so a long stretch of other events can't hold an operator's request.
pub(super) const BACKLOG_PAGES: usize = 100;
/// Pages a person's look at recent events reads back at most.
pub const RECENT_EVENT_PAGES: usize = 10;

pub const RUN_EVENT: &str = "run_event";
pub const MAX_SENSOR_TIMEOUT_SECONDS: u32 = 600;
pub const MAX_SENSOR_RUN_REQUESTS: usize = 100;
pub(crate) const SENSOR_WORK_GRACE_SECONDS: i64 = 300;
/// A tick in flight.
pub(crate) const TICK_RUNNING: &str = "running";
/// A tick whose function returned `None`.
pub(crate) const TICK_HANDLED: &str = "handled";
/// A tick whose function returned a `SkipReason`.
pub(crate) const TICK_SKIPPED: &str = "skipped";
/// A tick whose function asked for runs.
pub(crate) const TICK_STARTED: &str = "started";
/// Why a tick's details are missing.
pub(crate) const UNREADABLE_TICK: &str =
    "this tick was recorded by an earlier release and can't be read";
/// The tick phases a failing streak counts: failed, timed out, or abandoned because the location didn't answer.
pub(crate) const FAILING_TICK_PHASES: &str = "(phase IN ('failed','timed_out') OR (phase='abandoned' AND fact_json -> 'outcome' ->> 'reason'='unanswered'))";
/// The newest requested tick of each current sensor, found through the evaluation-history index.
pub(crate) const NEWEST_SENSOR_TICKS: &str = "SELECT t.trigger_id, (SELECT x.evaluation_id FROM {prefix}sensor_evaluation_events x \
     WHERE x.trigger_id=t.trigger_id AND x.phase='requested' ORDER BY x.occurred_at DESC LIMIT 1) AS evaluation_id \
     FROM {prefix}triggers t WHERE t.location_id=$1 AND t.target=$2 AND t.kind='sensor' AND t.removed_in_snapshot_id IS NULL";
/// The failure code of a tick whose function raised.
pub const FUNCTION_FAILED: &str = "sensor_function_failed";
/// The failure code of a tick whose function asked for a job the target doesn't publish.
pub const UNKNOWN_JOB: &str = "unknown_job";
