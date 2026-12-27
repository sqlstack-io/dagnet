CREATE INDEX IF NOT EXISTS {prefix}heartbeat_retention ON {prefix}lifecycle_event_log (occurred_at, storage_id)
    WHERE producer='platform' AND event_type='platform_heartbeat' AND run_id IS NULL;
CREATE INDEX IF NOT EXISTS {prefix}scheduler_retention ON {prefix}lifecycle_event_log (occurred_at, storage_id)
    WHERE producer='scheduler' AND run_id IS NULL;
