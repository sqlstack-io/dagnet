CREATE TABLE {prefix}publications (
    snapshot_id {uuid} PRIMARY KEY,
    location_id {uuid} NOT NULL REFERENCES {prefix}locations(location_id),
    target TEXT NOT NULL,
    name TEXT NOT NULL,
    source {json} NOT NULL,
    requested_at {time} NOT NULL,
    completed_at {time},
    generation BIGINT CHECK (generation > 0),
    error TEXT,
    CHECK ((completed_at IS NULL AND generation IS NULL AND error IS NULL)
        OR (completed_at IS NOT NULL AND (generation IS NULL) <> (error IS NULL))),
    UNIQUE (location_id, target, name, generation)
);
CREATE INDEX {prefix}publication_pending ON {prefix}publications(location_id, target, requested_at, snapshot_id)
    WHERE completed_at IS NULL;
CREATE TABLE {prefix}development_locations (
    project_path TEXT NOT NULL,
    target TEXT NOT NULL,
    location_id {uuid} NOT NULL UNIQUE REFERENCES {prefix}locations(location_id),
    PRIMARY KEY (project_path, target)
);
