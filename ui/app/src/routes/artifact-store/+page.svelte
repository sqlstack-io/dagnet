<script lang="ts">
	// Where `dgn server` keeps each target's published snapshots, laid out as SQLBuild's Connections page: one row per
	// target, its last check, and its source. The server never sends the store's credentials.
	import ConnectionList from '@sqlstack/dagnet-ui/connection-list.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import KeyValues from '@sqlstack/ui-kit/key-values.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { checkTitle, checkWords, listArtifactStores, sourceRows, storeSubtitle } from '$lib/artifact-stores';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';

	// Refused reads are audited, so only an administrator asks.
	const admin = $derived(place.can('user.manage'));
	const stores = createResource(async () => (admin ? listArtifactStores() : []), [], { serverWide: true });
	const now = useNow();
	const rows = $derived(
		(stores.data ?? []).map((s) => ({ connection: s, name: s.target, subtitle: storeSubtitle(s), failed: !s.reachable, total: 0, bad: 0, fullAt: null }))
	);
</script>

<Topbar title="Artifact store" />

{#if !admin}
	<p class="refused">Only an administrator sees where the server keeps its files.</p>
{:else}
	<ConnectionList all={rows} resource={stores} now={now.value} label="Target" noun="artifact store" searchPlaceholder="Search targets">
		{#snippet check(s)}
			<span class="check" title={checkTitle(s)}>
				<StatusLabel tone={s.reachable ? 'var(--sb-success)' : 'var(--sb-error)'} label={checkWords(s, now.value)} />
				<span class="origin">on this page · {s.check_ms} ms</span>
			</span>
		{/snippet}
		{#snippet test()}
			<Button variant="outline" size="sm" disabled={stores.loading} onclick={() => stores.refresh()}>Check again</Button>
		{/snippet}
		{#snippet facts(s)}
			<KeyValues rows={sourceRows(s)} />
			{#if s.problem}<KeyValues rows={[{ label: 'Problem', value: s.problem, tone: 'var(--sb-error)' }]} />{/if}
		{/snippet}
	</ConnectionList>
{/if}

<style>
	.refused {
		padding: 24px;
		color: var(--muted-foreground);
		font-size: 13px;
	}
	.check {
		display: inline-flex;
		min-width: 0;
		flex-direction: column;
		gap: 1px;
		white-space: nowrap;
	}
	.origin {
		padding-left: 15px;
		color: var(--muted-foreground);
		font-size: 12px;
	}
</style>
