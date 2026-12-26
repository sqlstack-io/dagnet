<script lang="ts">
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import DatabaseIcon from '@lucide/svelte/icons/database';
	import RotateCwIcon from '@lucide/svelte/icons/rotate-cw';
	import { freshnessOf, type SyncedCopy } from '../plan-freshness';

	// Beside a preview: how old the synced copy it was planned from is, what only the run can tell, and a way to plan
	// against the live warehouse instead. A preview planned live says so and offers nothing.
	let {
		copy,
		clock,
		checking = false,
		oncheck
	}: {
		/** The synced copy the preview was planned from; null when it was planned against the live warehouse. */
		copy: SyncedCopy | null;
		clock: { readonly now: number };
		/** A live plan is under way. */
		checking?: boolean;
		/** Plans against the live warehouse and replaces the preview; without it, no Check live button. */
		oncheck?: () => void;
	} = $props();

	const shown = $derived(freshnessOf(copy, clock.now));
</script>

<span class="freshness" data-testid="plan-freshness">
	<span class="age" class:pending={copy && !copy.syncedAt} title={shown.title} data-testid="plan-freshness-age"><DatabaseIcon />{shown.label}</span>
	{#if shown.unknown}<span class="sb-tag chip" title={shown.unknown.title} data-testid="plan-unknown-until-run">{shown.unknown.label}</span>{/if}
	{#if copy && oncheck}
		<Button variant="ghost" size="sm" onclick={oncheck} disabled={checking} title="Plan against the live warehouse now, and show that plan instead" data-testid="plan-check-live">
			<RotateCwIcon class={checking ? 'animate-spin' : ''} />{checking ? 'Checking live…' : 'Check live'}
		</Button>
	{/if}
</span>

<style>
	.freshness {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		min-width: 0;
		white-space: nowrap;
	}
	.age {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		color: var(--sb-text-faint);
		font-size: 12px;
	}
	.age :global(svg) {
		width: 13px;
		height: 13px;
	}
	.age.pending {
		color: var(--sb-warning);
	}
</style>
