<script lang="ts">
	import RefreshButton from '../refresh-button.svelte';
	import NoAccess from '../no-access.svelte';
	import AssignmentList from './assignment-list.svelte';
	import AuditMini from './audit-mini.svelte';
	import PersonDetail from '@sqlstack/dagnet-ui/person-detail.svelte';
	import { accountSourceLabel } from './labels';
	import { createAccessDirectory } from './access-directory.svelte';
	import { peopleHost } from './host';
	import AccountMenu from './account-menu.svelte';

	const app = peopleHost();

	// A person's page below the app's top bar.
	let { name }: { name: string } = $props();
	const d = createAccessDirectory();
	const account = $derived(d.accounts.data?.find((a) => a.name === name && a.kind === 'user') ?? null);
	const canSee = $derived(app.can('user.manage') || app.can('role.assign'));
	function changed() {
		d.refresh();
	}
</script>

<RefreshButton onclick={changed} />

{#if !canSee}
	<NoAccess what="people" requires={['user.manage', 'role.assign']} label={app.auditActionLabel} />
{:else}
	<PersonDetail {name} {account} loaded={!!d.accounts.data} you={account?.name === app.user?.name} canAssign={app.can('role.assign')} now={app.now} to={app.to} sourceLabel={accountSourceLabel}>
		{#snippet menu(a)}<AccountMenu account={a} onchange={changed} />{/snippet}
		{#snippet roles(a)}<AssignmentList principal={a} assignments={d.assignments.data ?? []} rolesByLocation={d.rolesByLocation} onchange={changed} />{/snippet}
		{#snippet activity(a)}<AuditMini actor={a.name} />{/snippet}
	</PersonDetail>
{/if}
