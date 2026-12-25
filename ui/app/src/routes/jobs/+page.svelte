<script lang="ts">
	import JobList from '@sqlstack/dagnet-ui/job-list.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { PRODUCT, openRow, to } from '$lib/app';
	import { listJobs, listTriggers } from '$lib/jobs';
	import { TRIGGER_CHANGES_REFUSED } from '$lib/labels';
	import { createResource } from '$lib/resource.svelte';
	import { useNow } from '$lib/now.svelte';

	const jobs = createResource(listJobs, ['jobs', 'runs', 'snapshot']);
	const triggers = createResource(listTriggers, ['triggers', 'ticks']);
	const now = useNow();
</script>

<Topbar title="Jobs" />
<JobList {jobs} {triggers} {to} {openRow} now={now.value} canToggle={false} refusal={TRIGGER_CHANGES_REFUSED} toggle={() => {}} />
