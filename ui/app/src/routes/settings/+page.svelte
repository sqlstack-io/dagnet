<script lang="ts">
	import PermissionTable from '@sqlstack/dagnet-ui/permission-table.svelte';
	import Settings from '@sqlstack/dagnet-ui/settings.svelte';
	import { toServerSettings, type RetentionKey, type ServerSettingsWire } from '@sqlstack/dagnet-ui/settings';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { PRODUCT } from '$lib/app';
	import { useNow } from '$lib/now.svelte';
	import { person } from '$lib/person.svelte';
	import { PERMISSIONS, type Action } from '$lib/permissions';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { readAt } from '$lib/runs';

	/** What `dgn server` keeps; it samples no warehouse statistics. */
	const KEPT: RetentionKey[] = ['audit_days', 'run_log_days', 'run_logs_kept', 'run_summary_days', 'snapshots_kept', 'state_history_versions', 'platform_alert_days', 'location_health_days', 'scheduler_event_days', 'sensor_evaluation_days', 'heartbeat_days'];
	// Refused reads are audited. Only request the server facts for administrators.
	const admin = $derived(place.can('user.manage'));
	const settings = createResource(async () => (admin ? toServerSettings(await readAt<ServerSettingsWire>('/api/admin/server'), KEPT) : null), [], { serverWide: true });
	const now = useNow();
	const user = $derived.by(() => {
		const access = person.bootstrap?.access;
		return access ? { kind: 'user' as const, name: access.name, displayName: access.name } : null;
	});
	/** The permissions in the location chosen, reads first, then what changes data or administers the server. */
	const groups = $derived.by(() => {
		const actions = Object.keys(PERMISSIONS) as Action[];
		return [
			{ label: 'Read', actions: actions.filter((a) => !PERMISSIONS[a].risky) },
			{ label: 'Change', actions: actions.filter((a) => PERMISSIONS[a].risky) }
		];
	});
</script>

<Topbar title="Settings" />

<Settings settings={admin ? settings : null} {user} now={now.value}>
	{#snippet permissions()}
		<PermissionTable {groups} can={(action) => place.can(action)}>
			{#snippet name(action)}<span title={PERMISSIONS[action].description}>{PERMISSIONS[action].label} <code>{action}</code></span>{/snippet}
		</PermissionTable>
	{/snippet}
</Settings>

<style>
	code {
		color: var(--sb-text-faint);
		font-family: var(--font-mono);
		font-size: 11px;
	}
</style>
