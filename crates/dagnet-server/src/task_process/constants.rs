use std::time::Duration;
/// How often a task process sends its heartbeat.
pub(crate) const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(10);
/// How long a supervisor waits after SIGTERM before it kills a task process with no Python step reported stopping.
pub const STOP_WAIT: Duration = Duration::from_secs(60);
/// The server stops a task process whose run it hasn't had a heartbeat from for this long, and only then releases the run's claims.
pub const TASK_PROCESS_SILENCE_LIMIT: Duration = Duration::from_secs(600);
/// What a task process leaves between stopping itself and the server's silence limit: a heartbeat interval, a request timeout and cancelling its statements.
pub(crate) const CONTROL_STOP_MARGIN: Duration = Duration::from_secs(120);
/// The longest grace period, so a task process always stops itself before the server would stop it.
pub const MAX_CONTROL_GRACE: Duration =
    Duration::from_secs(TASK_PROCESS_SILENCE_LIMIT.as_secs() - CONTROL_STOP_MARGIN.as_secs());
/// The shortest grace a task process gives Python steps it stops after losing its server.
pub(crate) const MIN_LOST_CONTROL_GRACE: Duration = Duration::from_secs(5);
