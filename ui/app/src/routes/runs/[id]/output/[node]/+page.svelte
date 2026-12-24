<script lang="ts">
	import { page } from '$app/state';
	import NodeOutput from '@sqlstack/dagnet-ui/node-output.svelte';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { PRODUCT, to } from '$lib/app';
	import { place } from '$lib/place.svelte';
	import { outputClient } from '$lib/runs';

	const host = {
		app: {
			get scope() {
				return place.scope;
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
