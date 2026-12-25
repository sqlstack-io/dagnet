<script lang="ts">
	import DiscoveredFacts from '@sqlstack/dagnet-ui/discovered-facts.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import Loading from '@sqlstack/ui-kit/loading.svelte';
	import PageBody from '@sqlstack/ui-kit/page-body.svelte';
	import Panel from '@sqlstack/ui-kit/panel.svelte';
	import RelativeTime from '@sqlstack/ui-kit/list/relative-time.svelte';
	import { PRODUCT } from '$lib/app';
	import { readDiscovered } from '$lib/discovered';
	import { useNow } from '$lib/now.svelte';
	import { createResource } from '$lib/resource.svelte';

	const discovered = createResource(readDiscovered, ['snapshot']);
	const now = useNow();
</script>

<Topbar product={PRODUCT} title="Discovered" />
<PageBody>
	{#if discovered.error}
		<p class="note">{discovered.error}</p>
	{:else if discovered.data === undefined}
		<Loading />
	{:else if !discovered.data || discovered.data.sets.length === 0}
		<p class="note">The current snapshot discovers nothing. An asset with <code>for_each</code> over a discovered set lists its set here once the project is published.</p>
	{:else}
		<p class="note">Generation {discovered.data.generation}, published <RelativeTime value={discovered.data.publishedAt} />.</p>
		{#each discovered.data.sets as set (set.name)}
			<Panel title={set.name} note={`${set.items === 1 ? '1 item' : `${set.items} items`} · read by ${set.assets.join(', ') || 'no asset'}`}>
				<DiscoveredFacts {set} now={now.value} />
			</Panel>
		{/each}
	{/if}
</PageBody>

<style>
	.note {
		margin: 0 0 16px;
		color: var(--text-muted);
	}
</style>
