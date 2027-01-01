CREATE TABLE {prefix}installation (
    singleton BIGINT PRIMARY KEY CHECK (singleton = 1),
    installation_id {uuid} NOT NULL,
    created_at {time} NOT NULL
);
