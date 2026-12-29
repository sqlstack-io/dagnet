<script lang="ts">
	import Topbar from '$lib/components/app-topbar.svelte';
	import CalendarNotices from '$lib/components/calendar-notices.svelte';
	import Status from '@sqlstack/dagnet-ui/status.svelte';
	import { health, PRODUCT } from '$lib/app';

	/** Wall clock, ticking every second, for ages and elapsed times. */
	let now = $state(Date.now());
	$effect(() => {
		const tick = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(tick);
	});
</script>

<Topbar title="Status" />
<CalendarNotices {now} server />
<Status {health} {now} />
