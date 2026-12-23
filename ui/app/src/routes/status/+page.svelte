<script lang="ts">
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import Status from '@sqlstack/dagnet-ui/status.svelte';
	import { health, PRODUCT } from '$lib/app';

	/** Wall clock, ticking every second, for ages and elapsed times. */
	let now = $state(Date.now());
	$effect(() => {
		const tick = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(tick);
	});
</script>

<Topbar product={PRODUCT} title="Status" />
<Status {health} {now} />
