ALTER TABLE {prefix}publications ADD COLUMN published_by {uuid} REFERENCES {prefix}principals(principal_id);
CREATE INDEX {prefix}publication_publisher ON {prefix}publications(published_by);
