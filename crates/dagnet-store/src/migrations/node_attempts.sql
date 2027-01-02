CREATE TABLE {prefix}node_attempts (
    run_id {uuid} NOT NULL,
    node_key TEXT NOT NULL,
    attempt BIGINT NOT NULL CHECK (attempt > 0),
    claim_id {uuid} NOT NULL,
    worker_session_id {uuid} NOT NULL,
    event_kind TEXT NOT NULL CHECK (event_kind IN ('claim', 'finish')),
    recorded_at {time} NOT NULL,
    expires_at {time} NOT NULL,
    outcome TEXT,
    PRIMARY KEY (run_id, node_key, attempt, event_kind),
    UNIQUE (claim_id, event_kind),
    FOREIGN KEY (run_id, node_key) REFERENCES {prefix}run_nodes(run_id, node_key) ON DELETE CASCADE,
    CHECK ((event_kind='claim' AND outcome IS NULL AND expires_at>recorded_at)
        OR (event_kind='finish' AND outcome IS NOT NULL AND outcome IN ('success','failed','cancelled','expired')))
);
