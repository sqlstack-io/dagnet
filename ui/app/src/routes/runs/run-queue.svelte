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

	let error = $state<string | null>(null);
	let cancelling = $state<Set<string>>(new Set());

	// The server decides whether the person may cancel; its refusal shows above the queue.
	async function cancel(runId: string) {
		error = null;
		cancelling = new Set([...cancelling, runId]);
		try {
			await cancelRun(runId);
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		} finally {
			cancelling = new Set([...cancelling].filter((id) => id !== runId));
		}
	}
</script>

{#if error}<div class="queue-error">{error}</div>{/if}
<RunQueue {entries} {resource} {now} {to} {openRow} {runKindOriginLabel}>
	{#snippet cancelButton(id: string)}
		<Button variant="outline" size="sm" disabled={cancelling.has(id)} onclick={() => cancel(id)}>Cancel</Button>
	{/snippet}
</RunQueue>

<style>
	.queue-error {
		padding: 8px 20px;
		color: var(--sb-error);
		font-size: 12.5px;
	}
</style>
