<script lang="ts">
	import TriggerList from '@sqlstack/dagnet-ui/trigger-list.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import CalendarNotices from '$lib/components/calendar-notices.svelte';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { listTriggers } from '$lib/jobs';
	import { TRIGGER_CHANGES_REFUSED, triggerKindHelp, triggerKindLabel } from '$lib/labels';
	import { createResource } from '$lib/resource.svelte';
	import { useNow } from '$lib/now.svelte';
	import { getCalendars } from '$lib/health';
	import { calendarNotice } from '@sqlstack/dagnet-ui/problems';
	import { place } from '$lib/place.svelte';

	const triggers = createResource(listTriggers, ['triggers', 'ticks', 'runs', 'snapshot']);
	const now = useNow();
	const calendars = getCalendars();
	const renewals = $derived(new Map(calendars()
		.filter(c => !place.snapshot && c.location_id === place.scope?.locationId && c.target === place.scope.target)
		.map(c => [c.trigger_id, {
			warning: calendarNotice(c, now.value).warning,
			refresh: 'generation' in c && !c.failure && !c.pending_since ? c.refresh_at : null
		}] as const)));
</script>

<Topbar title="Triggers" />
<CalendarNotices now={now.value} />
<TriggerList {triggers} {renewals} {openRow} {to} now={now.value} canToggle={false} refusal={TRIGGER_CHANGES_REFUSED} canSkip={false} {triggerKindHelp} {triggerKindLabel} setStates={() => null} resetDefault={() => null} />
