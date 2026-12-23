<script lang="ts">
	import { page } from '$app/state';
	import NodeOutput from '@sqlstack/dagnet-ui/node-output.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT, to } from '$lib/app';
	import { person } from '$lib/person.svelte';
	import { outputClient } from '$lib/runs';

	/** The first location target the person may view; `dgn server` serves one target per location. */
	const place = $derived(person.bootstrap?.access.locations[0] ?? null);
	const host = {
		app: {
			get scope() {
				return place ? { locationId: place.location_id, target: place.target } : null;
			},
			client: outputClient
		},
		get url() {
			return page.url;
		},
		to
	};
</script>

<Topbar product={PRODUCT} title="Runs" />
<NodeOutput {host} runId={page.params.id ?? ''} nodeKey={page.params.node ?? ''} />
