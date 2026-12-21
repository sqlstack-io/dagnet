//! Integer shares avoid rounding a nearly full device back into service.

pub const WHOLE: u64 = 1_000_000;
pub(in crate::resources) const HEARTBEAT_TTL_MS: i64 = 30_000;
pub(in crate::resources) const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS {prefix}resource_pools (worker_id TEXT PRIMARY KEY, pool TEXT NOT NULL, enforcement TEXT NOT NULL, expires_ms BIGINT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS {prefix}resource_units (worker_id TEXT PRIMARY KEY, units TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS {prefix}tasks (task_id TEXT PRIMARY KEY, pool TEXT NOT NULL, position BIGINT UNIQUE NOT NULL, deadline_ms BIGINT NOT NULL, request TEXT NOT NULL, finished_ms BIGINT, outcome TEXT)",
    "CREATE INDEX IF NOT EXISTS {prefix}waiting_tasks ON {prefix}tasks(pool, position) WHERE finished_ms IS NULL",
    "CREATE TABLE IF NOT EXISTS {prefix}resource_leases (task_id TEXT PRIMARY KEY, lease_id TEXT UNIQUE NOT NULL, worker_id TEXT NOT NULL, grants TEXT NOT NULL)",
    "CREATE INDEX IF NOT EXISTS {prefix}leased_units ON {prefix}resource_leases(worker_id)",
];
