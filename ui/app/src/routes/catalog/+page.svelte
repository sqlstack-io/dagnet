<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import CatalogList from '@sqlstack/dagnet-ui/catalog/catalog-list.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import ChoiceFilter from '@sqlstack/ui-kit/list/choice-filter.svelte';
	import PlayIcon from '@lucide/svelte/icons/play';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import { openRow, PRODUCT, to } from '$lib/app';
	import { KIND_TABS, useCatalog, VOCABULARY, type AssetCatalogNode } from '$lib/catalog';
	import { readDiscovered } from '$lib/discovered';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { planHref } from '$lib/selection';

	const catalog = useCatalog();
	const discovered = createResource(readDiscovered, ['snapshot']);
	const now = useNow();
	/** Discovered sets the person filters by: a node shows when it reads one of them or is one of its items. */
	let sets = $state<string[]>([]);
	const readers = $derived.by(() => {
		const keys = new Set<string>();
		for (const set of discovered.data?.sets ?? []) {
			if (!sets.includes(set.name)) continue;
			for (const asset of set.assets) keys.add(asset.includes(':') ? asset : `asset:${asset}`);
			for (const node of set.nodes) keys.add(node.key);
		}
		return keys;
	});
	const host = {
		url: page.url,
		replaceUrl: (url: URL) => goto(url, { replaceState: true, noScroll: true, keepFocus: true }),
		to,
		openRow,
		get now() {
			return now.value;
		},
		catalog,
		vocabulary: VOCABULARY,
		readOnly: false,
		kindTabs: KIND_TABS,
		nodeHref: (key: string) => `/catalog/${encodeURIComponent(key)}`,
		filter: {
			keep: (n: AssetCatalogNode) => !sets.length || readers.has(n.key),
			control: discoveredFilter
		}
	};
	const refusal = $derived(place.can('job.run') ? null : 'Requires job.run');
</script>

{#snippet discoveredFilter()}
	{#if discovered.data?.sets.length}
		<ChoiceFilter multiple label="Discovered" bind:values={sets} options={discovered.data.sets.map((s) => ({ value: s.name, label: s.name, count: s.items }))} />
	{/if}
{/snippet}

<CatalogList {host}>
	{#snippet topbar({ selection, shown, narrowed })}
		<Topbar product={PRODUCT} title="Catalog">
			<Button variant="ghost" size="icon-bar" onclick={() => catalog.refresh()} title="Read the catalog again" aria-label="Refresh"><RefreshCwIcon /></Button>
			<span title={refusal ?? 'Open the plan for the nodes listed'}>
				<Button size="bar" variant="default" disabled={refusal !== null} onclick={() => goto(to(planHref(narrowed ? { select: shown.map((n) => n.key).join(' '), exclude: '' } : selection)))}
					><PlayIcon class="size-3.5 fill-current stroke-none" />Execute{narrowed ? ` ${shown.length}` : ''}</Button
				>
			</span>
		</Topbar>
	{/snippet}
</CatalogList>
