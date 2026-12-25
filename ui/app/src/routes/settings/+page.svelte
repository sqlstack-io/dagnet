<script lang="ts">
	import Settings from '@sqlstack/dagnet-ui/settings.svelte';
	import { toServerSettings, type RetentionKey, type ServerSettingsWire } from '@sqlstack/dagnet-ui/settings';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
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

<Topbar product={PRODUCT} title="Settings" />

<Settings settings={admin ? settings : null} {user} now={now.value}>
	{#snippet permissions()}
		<!-- raw-table: a permission matrix grouped by risk, with one group label per block of rows -->
		<table class="caps">
			<tbody>
				{#each groups as group (group.label)}
					{#each group.actions as c, i (c)}
						<tr class:off={!place.can(c)}>
							<td class="risk">{i === 0 ? group.label : ''}</td>
							<td class="mark" title={place.can(c) ? 'You can' : 'You can’t'}>{place.can(c) ? '✓' : '—'}</td>
							<td title={PERMISSIONS[c].description}>{PERMISSIONS[c].label} <code>{c}</code></td>
						</tr>
					{/each}
				{/each}
			</tbody>
		</table>
	{/snippet}
</Settings>

<style>
	.caps {
		width: 100%;
		margin-top: 12px;
		border-collapse: collapse;
		font-size: 12.5px;
	}
	.caps td {
		padding: 3px 8px 3px 0;
		vertical-align: baseline;
	}
	.caps .risk {
		width: 100px;
		color: var(--sb-text-faint);
		font-size: 11.5px;
	}
	.caps .mark {
		width: 18px;
		color: var(--sb-success);
	}
	.caps code {
		color: var(--sb-text-faint);
		font-family: var(--font-mono);
		font-size: 11px;
	}
	.caps tr.off td {
		color: var(--sb-text-faint);
	}
</style>
