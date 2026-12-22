CREATE TABLE {prefix}publication_approvals (
    flow_id {uuid} PRIMARY KEY,
    client_hash TEXT NOT NULL UNIQUE,
    browser_hash TEXT NOT NULL UNIQUE,
    location_id {uuid} NOT NULL REFERENCES {prefix}locations(location_id),
    target TEXT NOT NULL,
    checkout {json} NOT NULL,
    expires_at {time} NOT NULL,
    approved_by {uuid} REFERENCES {prefix}principals(principal_id),
    snapshot_id {uuid} UNIQUE REFERENCES {prefix}publications(snapshot_id)
);
CREATE INDEX {prefix}publication_expiry ON {prefix}publication_approvals(expires_at);
CREATE INDEX {prefix}publication_location ON {prefix}publication_approvals(location_id);
CREATE INDEX {prefix}publication_approver ON {prefix}publication_approvals(approved_by);
