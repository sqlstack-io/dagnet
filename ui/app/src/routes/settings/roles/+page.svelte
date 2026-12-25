<script lang="ts">
	import RoleList from '@sqlstack/dagnet-ui/role-list.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT, openRow, to } from '$lib/app';
	import NoAccess from '@sqlstack/dagnet-ui/no-access.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { listRoles } from '$lib/settings';

	const allowed = $derived(place.can('role.assign'));
	const roles = createResource((scope) => (allowed ? listRoles(scope) : Promise.resolve([])), ['snapshot']);
</script>

<Topbar product={PRODUCT} title="Roles" />
{#if allowed}
	<RoleList {roles} {openRow} {to} />
{:else}
	<NoAccess what="roles" requires="role.assign" />
{/if}
