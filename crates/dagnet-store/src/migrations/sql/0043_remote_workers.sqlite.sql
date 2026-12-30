ALTER TABLE {prefix}sandbox_worker_sessions ADD COLUMN slot_count BIGINT NOT NULL DEFAULT 1 CHECK (slot_count > 0);
ALTER TABLE {prefix}sandbox_worker_sessions ADD COLUMN secret_hash TEXT;
ALTER TABLE {prefix}runs ADD COLUMN sandbox_worker_session_id {uuid} REFERENCES {prefix}sandbox_worker_sessions(session_id);
