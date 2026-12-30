//! Keys common to project hosts and the limits used at both ends of a declaration.
pub const POOLS_KEY: &str = "pools";
pub const MAX_POOL_LIMIT: i64 = 10_000;
pub const PROJECT_KEYS: &[&str] = &[
    "name",
    "default_target",
    "targets",
    "settings",
    "vars",
    "janitor",
    "control",
    POOLS_KEY,
    "env_file",
];
pub const TARGET_KEYS: &[&str] = &[
    "vars",
    "execution_limits",
    "concurrency",
    POOLS_KEY,
    "env_file",
    "control",
];
pub const LOCAL_KEYS: &[&str] = &["target", "targets", "settings", "vars", "env_file"];
pub const SETTINGS_KEYS: &[&str] = &["concurrency", "cancel_grace"];
pub const JOB_SETTINGS_KEYS: &[&str] = &["vars", "concurrency", "fail_fast", "no_cache"];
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
    POOLS_KEY,
    "schedule",
    "retry",
    "resources",
    "settings",
];
pub const GROUP_KEYS: [&str; 11] = [
    "name",
    "description",
    "jobs",
    "targets",
    "owner",
    "overlap",
    POOLS_KEY,
    "schedule",
    "retry",
    "dependencies",
    "pin_version",
];
pub const SUGGESTION_CUTOFF: f64 = 0.6;
pub const LISTED_SUPPORTED_KEYS_LIMIT: usize = 12;
