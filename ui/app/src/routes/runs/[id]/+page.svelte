<script lang="ts">
	import { page } from '$app/state';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { readPublications } from '$lib/health';
	import { createResource } from '$lib/resource.svelte';
	import RunPage from './run-page.svelte';

	const publications = createResource(readPublications, ['snapshot']);
	const runId = $derived(page.params.id ?? '');
</script>

<Topbar title="Runs" subject={`Run ${runId.slice(0, 8)}`} {publications} />
{#key runId}
	<RunPage {runId} served={publications.loading || publications.error ? null : publications.data?.served ?? null} />
{/key}
