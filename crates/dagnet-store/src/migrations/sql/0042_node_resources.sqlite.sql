CREATE TABLE {prefix}node_resource_waits (
    run_id {uuid} NOT NULL,
    node_key TEXT NOT NULL,
    attempt BIGINT NOT NULL CHECK (attempt > 0),
    requested_at {time} NOT NULL,
    PRIMARY KEY (run_id, node_key),
    FOREIGN KEY (run_id, node_key) REFERENCES {prefix}run_nodes(run_id, node_key)
);
CREATE TABLE {prefix}node_resource_leases (
    lease_id {uuid} PRIMARY KEY,
    run_id {uuid} NOT NULL,
    node_key TEXT NOT NULL,
    attempt BIGINT NOT NULL CHECK (attempt > 0),
    session_id {uuid} NOT NULL REFERENCES {prefix}sandbox_worker_sessions(session_id),
    unit_id TEXT NOT NULL,
    amount_microunits BIGINT NOT NULL CHECK (amount_microunits >= 0),
    memory_bytes BIGINT NOT NULL CHECK (memory_bytes >= 0),
    expires_at {time} NOT NULL,
    CHECK (amount_microunits > 0 OR memory_bytes > 0),
    UNIQUE (run_id, node_key, unit_id),
    FOREIGN KEY (run_id, node_key) REFERENCES {prefix}run_nodes(run_id, node_key)
);
CREATE INDEX {prefix}node_resource_session ON {prefix}node_resource_leases(session_id, unit_id);
CREATE INDEX {prefix}node_resource_expiry ON {prefix}node_resource_leases(expires_at);
