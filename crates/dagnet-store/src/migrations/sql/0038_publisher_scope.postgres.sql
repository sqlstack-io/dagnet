ALTER TABLE {prefix}service_accounts ADD COLUMN publish_location {uuid} REFERENCES {prefix}locations(location_id);
ALTER TABLE {prefix}service_accounts ADD COLUMN publish_target TEXT;
