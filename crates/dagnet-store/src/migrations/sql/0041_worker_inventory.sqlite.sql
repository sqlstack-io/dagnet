CREATE TABLE {prefix}sandbox_worker_sessions (
    session_id {uuid} PRIMARY KEY,
    principal_id {uuid} REFERENCES {prefix}principals(principal_id),
    location_id {uuid} REFERENCES {prefix}locations(location_id),
    target TEXT,
    host_id {uuid} NOT NULL UNIQUE,
    enforcement TEXT NOT NULL CHECK (enforcement IN ('hard', 'watchdog', 'admission')),
    last_seen_at {time} NOT NULL,
    expires_at {time} NOT NULL,
    CHECK ((principal_id IS NULL AND location_id IS NULL AND target IS NULL)
        OR (principal_id IS NOT NULL AND location_id IS NOT NULL AND target IS NOT NULL))
);
CREATE INDEX {prefix}sandbox_worker_scope ON {prefix}sandbox_worker_sessions(location_id, target, expires_at);
CREATE INDEX {prefix}sandbox_worker_principal ON {prefix}sandbox_worker_sessions(principal_id);
CREATE TABLE {prefix}sandbox_worker_units (
    session_id {uuid} NOT NULL REFERENCES {prefix}sandbox_worker_sessions(session_id) ON DELETE CASCADE,
    unit_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    capacity_microunits BIGINT NOT NULL CHECK (capacity_microunits > 0),
    divisible BOOLEAN NOT NULL,
    memory_bytes BIGINT NOT NULL CHECK (memory_bytes >= 0),
    live_free_bytes BIGINT CHECK (live_free_bytes BETWEEN 0 AND memory_bytes),
    attributes {json} NOT NULL,
    PRIMARY KEY (session_id, unit_id)
);
