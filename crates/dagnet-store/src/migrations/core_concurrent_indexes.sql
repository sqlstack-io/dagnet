CREATE INDEX IF NOT EXISTS {prefix}location_work_session ON {prefix}location_work(session_id) WHERE session_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS {prefix}location_work_snapshot ON {prefix}location_work(snapshot_id);
CREATE INDEX IF NOT EXISTS {prefix}location_work_open ON {prefix}location_work(expires_at) WHERE completed_at IS NULL;
CREATE INDEX IF NOT EXISTS {prefix}location_work_expiry ON {prefix}location_work(expires_at);
CREATE INDEX IF NOT EXISTS {prefix}runs_sandbox_worker ON {prefix}runs(sandbox_worker_session_id) WHERE sandbox_worker_session_id IS NOT NULL;
