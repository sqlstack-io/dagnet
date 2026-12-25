<script lang="ts">
	import ConfirmDialog from '@sqlstack/dagnet-ui/confirm-dialog.svelte';
	import LostRunClaims from '@sqlstack/dagnet-ui/lost-run-claims.svelte';
	import type { LostRunBlock } from '@sqlstack/dagnet-ui/queue';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import ListToolbar from '@sqlstack/ui-kit/list/list-toolbar.svelte';
	import PageTabs from '@sqlstack/ui-kit/list/page-tabs.svelte';
	import { PRODUCT, to } from '$lib/app';
	import { confirmStopped, listLostRuns } from '$lib/lost-runs';
	import { useNow } from '$lib/now.svelte';
	import { person } from '$lib/person.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';

	const claims = createResource(listLostRuns, ['runs']);
	const now = useNow();
	/** SQLBuild's Renames & moves, Old names and Clean-up tabs act on warehouse tables, so Claims is the only tab here. */
	let tab = $state<'claims'>('claims');
	let query = $state('');
	let confirming = $state<LostRunBlock | null>(null);
	const blocks = $derived(claims.data ?? []);
	const q = $derived(query.trim().toLowerCase());
	const shownClaims = $derived(blocks.filter((b) => !q || `${b.runId} ${b.nodeKeys.join(' ')}`.toLowerCase().includes(q)));
</script>

<Topbar product={PRODUCT} title="Maintenance" />
<PageTabs bind:value={tab} tabs={[{ value: 'claims', label: 'Claims', count: blocks.length }]} />
<div class="flex min-h-0 flex-1 flex-col">
	<ListToolbar bind:query placeholder="Search runs and nodes" total={`${shownClaims.length} of ${blocks.length} lost runs`} counts={[]} />
	<LostRunClaims {claims} {shownClaims} now={now.value} {to} onconfirm={place.can('run.cancel') ? (block) => (confirming = block) : undefined} />
</div>

{#if confirming}
	{@const block = confirming}
	<ConfirmDialog
		open
		title="Confirm the run stopped?"
		body={`Run ${block.runId.slice(0, 8)} holds ${block.nodeKeys.length === 1 ? '1 node' : `${block.nodeKeys.length} nodes`}. Confirm only once you know its work has stopped: other runs then build those nodes again.`}
		confirm="Confirm stopped"
		destructive
		onconfirm={async () => {
			await confirmStopped(block.runId, `Confirmed stopped in the web UI by ${person.bootstrap?.access.name ?? 'a person'}`);
			claims.refresh();
		}}
		onclose={() => (confirming = null)}
	/>
{/if}
