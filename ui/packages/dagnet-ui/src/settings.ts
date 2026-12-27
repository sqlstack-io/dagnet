export type AuthMode = 'oidc' | 'trusted_proxy' | 'password' | 'disabled' | 'keys';
export type RetentionSetting = { name: string; value: string; description: string };

export type ServerSettings = {
	serverVersion: string;
	storage: 'postgresql' | 'sqlite';
	installedAt: string;
	/** A server starts only on the exact schema it creates, so a running server's schema is always current. */
	schemaChecksum: string;
	schemaAppliedAt: string;
	/** The control store's database size on disk. */
	storeBytes: number;
	authMode: AuthMode;
	/** Whether this server runs the scheduler; another server may hold the lease. */
	schedulerEnabled: boolean;
	retention: RetentionSetting[];
};

/** The server's own facts as `/api/admin/server` writes them; each server sends the retention it applies. */
export type ServerSettingsWire = {
	version: string;
	login_mode: AuthMode;
	scheduler: boolean;
	installation: { storage: 'postgresql' | 'sqlite'; installed_at: string; schema_checksum: string; schema_applied_at: string; store_bytes: number };
	retention: Partial<Record<RetentionKey, number | null>>;
};

export type RetentionKey =
	| 'audit_days'
	| 'run_log_days'
	| 'run_logs_kept'
	| 'run_summary_days'
	| 'snapshots_kept'
	| 'state_history_versions'
	| 'statistics_days'
	| 'platform_alert_days'
	| 'location_health_days'
	| 'scheduler_event_days'
	| 'sensor_evaluation_days'
	| 'heartbeat_days';

const UNTIL_REMOVED = 'Until removed';
const days = (n: number | null | undefined) => (n == null ? UNTIL_REMOVED : `${n} ${n === 1 ? 'day' : 'days'}`);
const count = (n: number | null | undefined) => (n == null ? UNTIL_REMOVED : String(n));

/** Each kind of record a server may keep, in the order the settings list them, and how its limit reads. */
const RETENTION: { key: RetentionKey; name: string; value: (n: number | null | undefined) => string; description: string }[] = [
	{ key: 'audit_days', name: 'Security audit log', value: days, description: 'Who did what, and every refusal.' },
	{ key: 'run_log_days', name: 'Run logs', value: days, description: 'What finished runs logged.' },
	{ key: 'run_logs_kept', name: 'Logged runs', value: count, description: 'Newest finished runs per location target that keep their logs.' },
	{ key: 'run_summary_days', name: 'Finished runs', value: days, description: 'Each finished run and its node statuses.' },
	{ key: 'snapshots_kept', name: 'Published versions', value: count, description: 'Kept for each location target; older versions are removed.' },
	{ key: 'state_history_versions', name: 'Builds and check results', value: count, description: 'Newest builds of each node and results of each check.' },
	{ key: 'statistics_days', name: 'Warehouse row counts', value: days, description: 'Row counts and sizes sampled from the warehouse.' },
	{ key: 'platform_alert_days', name: 'Platform problems', value: days, description: 'Late schedules, failed launches and locations that stopped checking in.' },
	{ key: 'location_health_days', name: 'Location check-ins', value: days, description: 'Health reports from location processes.' },
	{ key: 'scheduler_event_days', name: 'Scheduler events', value: days, description: "The scheduler's events that name no kept run." },
	{ key: 'sensor_evaluation_days', name: 'Sensor checks', value: days, description: 'Each sensor check. Where each sensor is up to is always kept.' },
	{ key: 'heartbeat_days', name: 'Server heartbeats', value: days, description: 'Check-ins from the servers themselves.' }
];

/** The server's own facts, with each of the `kinds` of record the product keeps that the server reports, and how long. */
export function toServerSettings(wire: ServerSettingsWire, kinds: readonly RetentionKey[] = RETENTION.map((row) => row.key), descriptions: Partial<Record<RetentionKey, string>> = {}): ServerSettings {
	const r = wire.retention;
	return {
		serverVersion: wire.version,
		storage: wire.installation.storage,
		installedAt: wire.installation.installed_at,
		schemaChecksum: wire.installation.schema_checksum,
		schemaAppliedAt: wire.installation.schema_applied_at,
		storeBytes: wire.installation.store_bytes,
		authMode: wire.login_mode,
		schedulerEnabled: wire.scheduler,
		retention: RETENTION.filter((row) => kinds.includes(row.key) && row.key in r).map((row) => ({ name: row.name, value: row.value(r[row.key]), description: descriptions[row.key] ?? row.description }))
	};
}
