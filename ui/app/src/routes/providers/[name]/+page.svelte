<script lang="ts">
	import { page } from '$app/state';
	import ProviderDetail from '@sqlstack/dagnet-ui/provider-detail.svelte';
	import UsedByGraph from '@sqlstack/dagnet-ui/provider-used-by-graph.svelte';
	import { usedCount } from '@sqlstack/dagnet-ui/provider-usage';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT, to } from '$lib/app';
	import { useCatalog, VOCABULARY } from '$lib/catalog';
	import { listProviders } from '$lib/jobs';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';

	const name = $derived(page.params.name ?? '');
	const providers = createResource(listProviders, ['snapshot']);
	// Node kinds come from the Catalog where it lists the node.
	const catalog = useCatalog();
	const kindByKey = $derived(new Map((catalog.data ?? []).map((n) => [n.key, n.kind])));
	// Every node, checks included, has its own page in the Catalog.
	const nodeHref = (key: string) => `/catalog/${encodeURIComponent(key)}`;
</script>

<Topbar product={PRODUCT} title="Providers" subject="{name} · Providers" />

<ProviderDetail {providers} {name} {to} {usedCount} location={place.current?.name ?? 'this location'}>
	{#snippet usage(provider)}
		<UsedByGraph {provider} catalogKind={(key) => kindByKey.get(key) ?? null} {to} selectorOf={VOCABULARY.selectorOf} {nodeHref} />
	{/snippet}
</ProviderDetail>
