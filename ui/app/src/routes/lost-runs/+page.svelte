<script lang="ts">
	import ConfirmDialog from '@sqlstack/dagnet-ui/confirm-dialog.svelte';
	import LostRunClaims from '@sqlstack/dagnet-ui/lost-run-claims.svelte';
	import type { LostRunBlock } from '@sqlstack/dagnet-ui/queue';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT, to } from '$lib/app';
	import { confirmStopped, listLostRuns } from '$lib/lost-runs';
	import { useNow } from '$lib/now.svelte';
	import { person } from '$lib/person.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';

	const claims = createResource(listLostRuns, ['runs']);
	const now = useNow();
	let search = $state('');
	let confirming = $state<LostRunBlock | null>(null);
	const shownClaims = $derived((claims.data ?? []).filter((b) => !search || b.runId.startsWith(search) || b.nodeKeys.some((k) => k.includes(search))));
</script>

<Topbar product={PRODUCT} title="Lost runs" />
<div class="flex min-h-0 flex-1 flex-col">
	<div class="bar">
		<input class="search" type="search" placeholder="Search runs and nodes" bind:value={search} />
	</div>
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

<style>
	.bar {
		padding: 12px 24px;
		border-bottom: 1px solid var(--border);
	}
	.search {
		width: 280px;
		padding: 5px 10px;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: var(--background);
		color: inherit;
	}
</style>
