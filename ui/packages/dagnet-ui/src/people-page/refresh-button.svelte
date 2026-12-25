<script lang="ts">
	import { peopleHost } from './host';

	// Pages update live, so the top bar shows no refresh while they do. This registers what the page reads
	// again when the person asks for fresh data.
	let { onclick }: { onclick: () => void } = $props();
	const host = peopleHost();

	$effect(() => {
		host.setPageRefresh(onclick);
		return () => host.setPageRefresh(null);
	});
</script>
