ALTER TABLE {prefix}publications ADD COLUMN retired_at {time};
ALTER TABLE {prefix}publications ADD COLUMN cleaned_at {time};
ALTER TABLE {prefix}publications ADD COLUMN last_run_at {time};
CREATE INDEX {prefix}publication_cleanup ON {prefix}publications(retired_at, snapshot_id)
    WHERE retired_at IS NOT NULL AND cleaned_at IS NULL;
