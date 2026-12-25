<script lang="ts">
	import ProviderList from '@sqlstack/dagnet-ui/provider-list.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { usedBySummary } from '@sqlstack/dagnet-ui/provider-usage';
	import { listProviders } from '$lib/jobs';
	import { createResource } from '$lib/resource.svelte';

	const providers = createResource(listProviders, ['snapshot']);
</script>

<Topbar title="Providers" />
<ProviderList {providers} {to} {openRow} {usedBySummary} />
