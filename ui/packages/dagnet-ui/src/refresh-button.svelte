<script lang="ts">
	import { pageRefreshHost } from './page-refresh';

	// Pages update live, so the top bar shows no refresh while they do. This registers what the page reads
	// again when the person asks for fresh data.
	let { onclick }: { onclick: () => void } = $props();
	const register = pageRefreshHost();

	$effect(() => {
		register(onclick);
		return () => register(null);
	});
</script>
