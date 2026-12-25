<script lang="ts">
	import type { Snippet } from 'svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import OutcomeStrip from '../outcome-strip.svelte';
	import { nodeOutcomeTone, statusLabel } from '../catalog/build-status';
	import type { CatalogNode } from '../catalog/types';

	// The Overview tab's status card: the node's status, its last build, the host's figures and its recent builds.
	// `children` goes last, such as SQLBuild's stale notices.
	let {
		node,
		recentOutcomes,
		lastBuilt,
		stats,
		children
	}: {
		node: CatalogNode;
		/** Oldest first; empty when the product does not report them. */
		recentOutcomes: string[];
		lastBuilt: Snippet;
		/** One `<div><span>Label</span><b>Value</b></div>` per figure. */
		stats: Snippet;
		children?: Snippet;
	} = $props();
	const status = $derived(statusLabel(node));
</script>

<section class="panel">
	<div class="status-top">
		{#if status}<StatusLabel tone={status.tone} label={status.label} muted={node.status === 'not_built'} />{/if}
		<span class="muted">{@render lastBuilt()}</span>
	</div>
	<div class="stat-grid">{@render stats()}</div>
	{#if recentOutcomes.length}
		<div class="strip"><OutcomeStrip outcomes={recentOutcomes} tones={nodeOutcomeTone} caption="Last {recentOutcomes.length} builds" /></div>
	{/if}
	{@render children?.()}
</section>

<style>
	.panel {
		padding: 16px;
		border: 1px solid var(--panel-border);
		box-shadow: var(--panel-shadow);
		border-radius: var(--radius);
		background: var(--card);
	}
	.status-top {
		display: flex;
		align-items: center;
		gap: 14px;
		font-size: 12.5px;
	}
	.muted {
		color: var(--muted-foreground);
	}
	.stat-grid {
		display: grid;
		grid-auto-columns: minmax(0, 1fr);
		grid-auto-flow: column;
		gap: 16px;
		margin-top: 14px;
	}
	.stat-grid :global(span) {
		display: block;
		color: var(--muted-foreground);
		font-size: 12px;
	}
	.stat-grid :global(b) {
		font-size: 18px;
		font-weight: 600;
		font-variant-numeric: tabular-nums;
	}
	.stat-grid :global(em) {
		margin-left: 6px;
		color: var(--muted-foreground);
		font-size: 11.5px;
		font-style: normal;
	}
	.stat-grid :global(em.up) {
		color: var(--sb-success);
	}
	.strip {
		margin-top: 16px;
	}
	@media (max-width: 767px) {
		.stat-grid {
			grid-auto-flow: row;
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}
</style>
