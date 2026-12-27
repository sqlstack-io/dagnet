<script lang="ts">
	import RunQueue from '@sqlstack/dagnet-ui/run-queue.svelte';
	import type { QueueEntry } from '@sqlstack/dagnet-ui/queue';
	import { runKindOriginLabel } from '@sqlstack/dagnet-ui/run-labels';
	import type { Run } from '@sqlstack/dagnet-ui/runs';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import type { Resource } from '@sqlstack/ui-kit/list/resource';
	import { openRow, to } from '$lib/app';
	import { cancelRun } from '$lib/run-page';

	let { entries, resource, now }: { entries: QueueEntry<Run>[]; resource: Resource<unknown>; now: number } = $props();
</script>

<RunQueue {entries} {resource} {now} {to} {openRow} {runKindOriginLabel}>
	{#snippet cancelButton(id, busy, cancel)}
		<Button variant="outline" size="sm" disabled={busy} onclick={() => cancel(() => cancelRun(id))}>Cancel</Button>
	{/snippet}
</RunQueue>
