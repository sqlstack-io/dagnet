<script lang="ts">
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import LineageView from '@sqlstack/dagnet-ui/lineage-page/lineage-view.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import PlayIcon from '@lucide/svelte/icons/play';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import { PRODUCT, to } from '$lib/app';
	import { useCatalog, VOCABULARY } from '$lib/catalog';
	import NodeFacts from '$lib/node-facts.svelte';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { planHref } from '$lib/selection';

	const catalog = useCatalog();
	const now = useNow();
	const byKey = $derived(new Map((catalog.data ?? []).map((n) => [n.key, n])));
	const host = {
		url: page.url,
		catalog,
		vocabulary: VOCABULARY,
		readOnly: false,
		nodeHref: (key: string) => to(`/catalog/${encodeURIComponent(key)}`)
	};
	const refusal = $derived(place.can('job.run') ? null : 'Requires job.run');
</script>

<LineageView {host}>
	{#snippet topbar(selection)}
		<Topbar product={PRODUCT} title="Lineage">
			<Button variant="ghost" size="icon-bar" onclick={() => catalog.refresh()} title="Read the catalog again" aria-label="Refresh"><RefreshCwIcon /></Button>
			<span title={refusal ?? 'Open the plan for what the selection bar selects'}>
				<Button size="bar" variant="default" disabled={refusal !== null} onclick={() => goto(to(planHref(selection)))}><PlayIcon class="size-3.5 fill-current stroke-none" />Execute</Button>
			</span>
		</Topbar>
	{/snippet}
	{#snippet detail(key)}
		<NodeFacts node={byKey.get(key)} now={now.value} />
	{/snippet}
</LineageView>
