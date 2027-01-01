//! Keys common to project hosts and the limits used at both ends of a declaration.
pub const JOB_CONCURRENCY_LIMITS_KEY: &str = "job_concurrency_limits";
pub const MAX_JOB_CONCURRENCY_LIMIT: i64 = 10_000;
pub const PROJECT_KEYS: &[&str] = &[
    "name",
    "default_target",
    "targets",
    "settings",
    "vars",
    "janitor",
    "control",
    JOB_CONCURRENCY_LIMITS_KEY,
    "env_file",
];
pub const TARGET_KEYS: &[&str] = &[
    "vars",
    "execution_limits",
    "concurrency",
    JOB_CONCURRENCY_LIMITS_KEY,
    "env_file",
    "control",
];
pub const LOCAL_KEYS: &[&str] = &["target", "targets", "settings", "vars"];
pub const CONTROL_KEYS: &[&str] = &[
    "location",
    "server",
    "sync_at_least_every",
    "sync_retry_after",
    "plan_slots",
];
pub const TARGET_CONTROL_KEYS: &[&str] = &["allow_http_login"];
pub const MAX_PLAN_SLOTS: i64 = 32;
pub const SYNC_INTERVAL_HELP: &str =
    "must be a duration of at least '1m' such as '30m', or '0' or 'off' to turn safety syncs off";
pub const SYNC_RETRY_HELP: &str = "must be a duration of at least '1s' such as '30s'";
pub const SETTINGS_KEYS: &[&str] = &["concurrency", "cancel_grace"];
pub const JOB_SETTINGS_KEYS: &[&str] = &[
    "vars",
    "concurrency",
    "fail_fast",
    "no_cache",
    "resources",
    "reuse",
];
pub const JOB_KEYS: [&str; 14] = [
    "name",
    "description",
    "select",
    "exclude",
    "clone",
    "janitor",
    "targets",
    "owner",
    "overlap",
    JOB_CONCURRENCY_LIMITS_KEY,
    "schedule",
    "retry",
    "container_limits",
    "settings",
];
pub const GROUP_KEYS: [&str; 11] = [
    "name",
    "description",
    "jobs",
    "targets",
    "owner",
    "overlap",
    JOB_CONCURRENCY_LIMITS_KEY,
    "schedule",
    "retry",
    "dependencies",
    "pin_version",
];
pub const SUGGESTION_CUTOFF: f64 = 0.6;
pub const LISTED_SUPPORTED_KEYS_LIMIT: usize = 12;
