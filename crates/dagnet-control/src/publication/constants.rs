//! Only successful publications receive a generation number.

pub const DEFAULT: &str = "default";
pub(super) const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS {prefix}publications (\
        snapshot_id TEXT PRIMARY KEY, location_id TEXT NOT NULL, target TEXT NOT NULL, name TEXT NOT NULL,\
        source TEXT NOT NULL, requested_ms BIGINT NOT NULL, completed_ms BIGINT, generation BIGINT,\
        compiled TEXT, error TEXT, UNIQUE(location_id,target,name,generation))",
    "CREATE TABLE IF NOT EXISTS {prefix}current_snapshots (\
        location_id TEXT NOT NULL,target TEXT NOT NULL,name TEXT NOT NULL,snapshot_id TEXT NOT NULL,\
        last_used_ms BIGINT NOT NULL, PRIMARY KEY(location_id,target,name))",
    "CREATE INDEX IF NOT EXISTS {prefix}awaiting_compile ON {prefix}publications(location_id,target,requested_ms) WHERE completed_ms IS NULL",
];
