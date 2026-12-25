<script lang="ts">
	import { page } from '$app/state';
	import RoleDetail from '@sqlstack/dagnet-ui/role-detail.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { PRODUCT, to } from '$lib/app';
	import NoAccess from '@sqlstack/dagnet-ui/no-access.svelte';
	import { auditActionLabel } from '$lib/permissions';
	import { permissionOf, type Action } from '$lib/permissions';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { locationKey, readRole } from '$lib/settings';

	const name = $derived(page.params.name ?? '');
	const allowed = $derived(place.can('role.assign'));
	const role = createResource((scope) => (allowed && name ? readRole(scope, name) : Promise.resolve(null)), ['snapshot']);
	const locations = $derived(place.choices.map((l) => ({ id: locationKey({ locationId: l.location_id, target: l.target }), name: l.name })));
</script>

<Topbar title="Roles" subject={name} />
{#if allowed}
	<RoleDetail
		{name}
		{role}
		{to}
		{locations}
		locationName={place.current?.name}
		nodeHref={(key) => to(`/catalog/${encodeURIComponent(key)}`)}
		holderHref={null}
		permissionOf={(action: Action) => permissionOf(action)}
	>
		{#snippet permission(action: Action)}<span title={action}>{permissionOf(action).label}</span>{/snippet}
		{#snippet code(definition: string)}<pre class="definition">{definition}</pre>{/snippet}
	</RoleDetail>
{:else}
	<NoAccess what="roles" requires="role.assign" label={auditActionLabel} />
{/if}

<style>
	.definition {
		margin: 0;
		padding: 12px;
		overflow: auto;
		font-size: 12px;
		background: var(--surface-subtle, transparent);
		border: 1px solid var(--border);
		border-radius: var(--radius);
	}
</style>
