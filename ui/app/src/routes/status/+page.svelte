<script lang="ts">
	import Topbar from '$lib/components/app-topbar.svelte';
	import CalendarNotices from '$lib/components/calendar-notices.svelte';
	import Status from '@sqlstack/dagnet-ui/status.svelte';
	import { health } from '$lib/app';
	import { getCalendars } from '$lib/health';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { readAt } from '$lib/runs';
	import type { components } from '@sqlstack/dagnet-ui/schema';

	const capacity = createResource(
		({ locationId, target }) => readAt<components['schemas']['WorkerCapacity'][]>(`/api/locations/${locationId}/targets/${encodeURIComponent(target)}/capacity?include_offline=true`),
		[], { everyMs: 10_000, scope: () => place.can('job.run') ? place.scope : null }
	);

	const calendars = getCalendars();
	const faults = $derived.by(() => {
		const reasons = new Map<string, Set<string>>();
		for (const c of calendars()) {
			if (!('generation' in c)) continue;
			const reason = c.failure === 'unsupported' ? 'Location too old to renew calendars.'
				: c.failure === 'source_unavailable' ? 'Published checkout unavailable.'
				: c.failure === 'expired' ? 'Calendar renewal timed out.'
				: c.failure ? 'Calendar renewal failed.'
				: c.pending_since && !c.recent_heartbeat ? 'Location not connected for calendar renewal.' : null;
			if (!reason) continue;
			const atLocation = reasons.get(c.location_id) ?? new Set<string>();
			atLocation.add(`${c.target}: ${reason}`);
			reasons.set(c.location_id, atLocation);
		}
		return reasons;
	});

	/** Wall clock, ticking every second, for ages and elapsed times. */
	let now = $state(Date.now());
	$effect(() => {
		const tick = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(tick);
	});
</script>

<Topbar title="Status" />
<CalendarNotices {now} server />
<Status {health} {now} {faults} capacity={place.scope && place.can('job.run') ? capacity : undefined} />
