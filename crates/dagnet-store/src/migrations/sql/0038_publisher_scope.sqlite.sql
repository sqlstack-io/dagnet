ALTER TABLE {prefix}service_accounts ADD COLUMN publish_location {uuid} REFERENCES {prefix}locations(location_id);
ALTER TABLE {prefix}service_accounts ADD COLUMN publish_target TEXT;
CREATE INDEX {prefix}service_accounts_publish_location ON {prefix}service_accounts(publish_location);
