CREATE TABLE {prefix}node_results (
    event_id {uuid} PRIMARY KEY,
    execution_id {uuid} NOT NULL UNIQUE,
    run_id {uuid} NOT NULL,
    location_id {uuid},
    target TEXT NOT NULL,
    store_hash TEXT NOT NULL,
    snapshot_id {uuid},
    snapshot_name TEXT NOT NULL,
    node_type TEXT NOT NULL,
    node_name TEXT NOT NULL,
    partition_key TEXT NOT NULL,
    item_key TEXT,
    status TEXT NOT NULL CHECK (status IN ('built', 'reused')),
    materialized BOOLEAN NOT NULL,
    requested_version TEXT NOT NULL,
    source_version TEXT NOT NULL,
    source_run_id {uuid} NOT NULL,
    source_execution_id {uuid} NOT NULL REFERENCES {prefix}node_results(execution_id),
    committed_at {time} NOT NULL,
    digest TEXT NOT NULL,
    cache_key TEXT,
    reason TEXT NOT NULL,
    ts {time} NOT NULL,
    CHECK ((location_id IS NULL) = (snapshot_id IS NULL)),
    CHECK ((status='built' AND source_execution_id=execution_id AND source_run_id=run_id AND requested_version=source_version)
        OR (status='reused' AND source_execution_id<>execution_id AND cache_key IS NOT NULL))
);
CREATE INDEX {prefix}result_candidates ON {prefix}node_results
    (location_id, target, store_hash, snapshot_name, cache_key, committed_at DESC, execution_id)
    WHERE status='built' AND cache_key IS NOT NULL;
CREATE INDEX {prefix}result_versions ON {prefix}node_results
    (location_id, target, store_hash, requested_version);
CREATE INDEX {prefix}result_sources ON {prefix}node_results(source_execution_id);
CREATE TABLE {prefix}fingerprints (
    event_id {uuid} PRIMARY KEY,
    execution_id {uuid} NOT NULL UNIQUE REFERENCES {prefix}node_results(execution_id),
    definition_hash TEXT NOT NULL,
    version_hash TEXT,
    definition_json {json} NOT NULL,
    metadata_json {json} NOT NULL,
    ts {time} NOT NULL
);
CREATE TABLE {prefix}consumption (
    event_id {uuid} PRIMARY KEY,
    execution_id {uuid} NOT NULL REFERENCES {prefix}node_results(execution_id),
    phase TEXT NOT NULL CHECK (phase IN ('committed', 'bound')),
    version_hash TEXT,
    input_count BIGINT NOT NULL CHECK (input_count >= 0),
    request_key TEXT NOT NULL,
    input_kind TEXT,
    input_name TEXT,
    input_version TEXT,
    source_run_id {uuid},
    read_mode TEXT,
    digest TEXT,
    evidence_json {json} NOT NULL,
    recorded_at {time} NOT NULL,
    UNIQUE (execution_id, request_key),
    CHECK ((input_count=0 AND request_key='' AND input_kind IS NULL AND input_name IS NULL)
        OR (input_count>0 AND request_key<>'' AND input_kind IS NOT NULL AND input_name IS NOT NULL AND read_mode IS NOT NULL))
);
