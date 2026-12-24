<script lang="ts">
	import { page } from '$app/state';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT } from '$lib/app';
	import RunPage from './run-page.svelte';

	const runId = $derived(page.params.id ?? '');
</script>

<Topbar product={PRODUCT} title="Runs" subject={`Run ${runId.slice(0, 8)}`} />
{#key runId}
	<RunPage {runId} />
{/key}
