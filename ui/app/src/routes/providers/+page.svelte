<script lang="ts">
	import ProviderList from '@sqlstack/dagnet-ui/provider-list.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { listProviders, type Provider } from '$lib/jobs';
	import { createResource } from '$lib/resource.svelte';

	const providers = createResource(listProviders, ['snapshot']);
	const plural = (count: number, noun: string) => `${count} ${noun}${count === 1 ? '' : 's'}`;
	const usedBySummary = (p: Provider) => [p.usedBy.length ? plural(p.usedBy.length, 'use') : null, p.jobs.length ? plural(p.jobs.length, 'job') : null].filter(Boolean).join(' · ') || 'Not used yet';
</script>

<Topbar product={PRODUCT} title="Providers" />
<ProviderList {providers} {to} {openRow} {usedBySummary} />
