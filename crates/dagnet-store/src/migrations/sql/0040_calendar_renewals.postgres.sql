CREATE TABLE {prefix}calendar_requests (
    request_id {uuid} PRIMARY KEY,
    location_id {uuid} NOT NULL,
    target TEXT NOT NULL,
    snapshot_id {uuid} NOT NULL,
    trigger_id {uuid} NOT NULL,
    activation {uuid} NOT NULL,
    refresh_at {time} NOT NULL,
    attempt BIGINT NOT NULL CHECK (attempt > 0),
    requested_at {time} NOT NULL,
    expires_at {time} NOT NULL,
    request_json {json} NOT NULL,
    UNIQUE (trigger_id, activation, refresh_at, attempt)
);
CREATE INDEX {prefix}calendar_poll ON {prefix}calendar_requests(location_id, target, expires_at);
CREATE TABLE {prefix}calendar_results (
    request_id {uuid} PRIMARY KEY,
    trigger_id {uuid} NOT NULL,
    snapshot_id {uuid} NOT NULL,
    activation {uuid} NOT NULL,
    completed_at {time} NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('activated', 'deactivated', 'renewed', 'failed', 'expired', 'superseded')),
    retry_at {time},
    failure TEXT,
    acceptance BIGINT,
    refresh_at {time},
    checkpoint_json {json},
    CHECK ((outcome IN ('activated', 'renewed')) = (acceptance IS NOT NULL)),
    CHECK ((acceptance IS NOT NULL) = (checkpoint_json IS NOT NULL)),
    UNIQUE (trigger_id, acceptance)
);
CREATE INDEX {prefix}calendar_checkpoint ON {prefix}calendar_results(trigger_id, snapshot_id, acceptance) WHERE acceptance IS NOT NULL;
CREATE UNIQUE INDEX {prefix}calendar_closed ON {prefix}calendar_results(trigger_id, snapshot_id, activation) WHERE outcome='deactivated';
