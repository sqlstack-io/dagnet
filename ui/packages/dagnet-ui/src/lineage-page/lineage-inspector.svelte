<script lang="ts">
	import type { Node } from '@xyflow/svelte';
	import type { Snippet } from 'svelte';
	import { tick } from 'svelte';
	import InspectorSection from '../inspector-section.svelte';
	import InspectorHead from '../inspector-head.svelte';
	import ViewSummaryPanel from '../lineage/view-summary.svelte';
	import type { ViewSummary } from '../lineage/view-summary';

	// Lineage's details panel: the selected node's facts, which the host draws in `detail`, or with nothing selected a
	// summary of what the graph draws or of the picked folder. `drawer` sits beside it, such as SQLBuild's SQL viewer.
	let {
		open,
		selected,
		folder,
		summary,
		filters,
		upstream,
		downstream,
		onref,
		kindPlural,
		nodeHref,
		width = $bindable(),
		onresized,
		detail,
		after,
		drawer
	}: {
		/** Whether the panel shows; the host's drawer stays open without it. */
		open: boolean;
		/** The cards selected on the graph. */
		selected: readonly Node[];
		/** The open box picked on the graph: its folder and what the graph draws in it. */
		folder: { folder: string; summary: ViewSummary } | null;
		/** What the graph draws, and what narrows or dims it, shown with nothing selected. */
		summary: ViewSummary;
		filters: string[];
		/** The selected node's immediate neighbours. */
		upstream: readonly string[];
		downstream: readonly string[];
		/** Selects a node named in the panel. */
		onref: (name: string) => void;
		kindPlural: (kind: string) => string;
		/** The node's own page, for the header's link; null while it has none to open. */
		nodeHref: (key: string) => string | null;
		width: number;
		/** The panel was resized, so the graph's width changed. */
		onresized: () => void;
		/** The selected node's facts, between its header and its dependencies. */
		detail: Snippet<[string]>;
		/** The selected node's facts below its dependencies, such as SQLBuild's Definition. */
		after?: Snippet<[string]>;
		/** Beside the panel, given the panel's `onref` to select a node it names. */
		drawer?: Snippet<[(name: string) => void]>;
	} = $props();

	const primary = $derived(selected[0]);
	const primarySlug = $derived(String(primary?.data.name ?? ''));
	const href = $derived(primarySlug ? nodeHref(primarySlug) : null);

	// Dragging the left edge resizes the panel; the page keeps the width so its reset can restore it.
	let inspectorDragging = $state(false);
	function startInspector(e: PointerEvent) {
		inspectorDragging = true;
		(e.target as HTMLElement).setPointerCapture(e.pointerId);
	}
	function onInspector(e: PointerEvent) {
		if (!inspectorDragging) return;
		// dragging the left edge: width grows as the pointer moves left
		width = Math.min(Math.max(480, window.innerWidth * 0.55), Math.max(380, window.innerWidth - e.clientX));
	}
	function endInspector(e: PointerEvent) {
		if (inspectorDragging) tick().then(onresized);
		inspectorDragging = false;
		try {
			(e.target as HTMLElement).releasePointerCapture(e.pointerId);
		} catch {}
	}
</script>

{@render drawer?.(onref)}
<!-- inspector (resizable) -->
{#if open}
<div class="inspector-panel relative shrink-0" style:width="{width}px" class:select-none={inspectorDragging}>
<!-- drag handle on the left edge -->
<div
	class="sb-inspector-handle absolute left-0 top-0 bottom-0 z-30 -ml-1 w-2 cursor-col-resize"
	onpointerdown={startInspector}
	onpointermove={onInspector}
	onpointerup={endInspector}
	role="separator"
	aria-label="Resize inspector"
	title="Drag to resize"
	tabindex="-1"
></div>
<aside class="sb-scroll flex h-full w-full flex-col overflow-x-hidden overflow-y-auto border-l border-border bg-card">
	{#if selected.length > 1}
		<div class="border-b border-border p-4">
			<div class="text-[15px] font-semibold">{selected.length} nodes selected</div>
			<div class="text-[var(--sb-text-faint)] mt-1 text-[11.5px]">
				{selected.map((n) => n.data.name).slice(0, 3).join(', ')}{selected.length > 3 ? '…' : ''}
			</div>
		</div>
	{:else if !primary && folder}
		<InspectorHead title={folder.folder.split('/').at(-1) ?? folder.folder} hint={`${folder.folder}/`}>
			{#snippet meta()}<span>Folder</span>{/snippet}
		</InspectorHead>
	{:else if primary}
		<InspectorHead title={String(primary?.data.label ?? primary?.data.name ?? '')} hint={String(primary?.data.name ?? '')} href={href ?? undefined} linkLabel="Catalog ↗" linkTitle="Open in Catalog">
			{#snippet meta()}
				<!-- From the selected card, so the header names the node at once, before its detail arrives. -->
				<span>{primary?.data.kind}</span>
				{#if primary?.data.group}<span>{primary.data.group}</span>{/if}
			{/snippet}
		</InspectorHead>
	{/if}
	<div class="insp-body">
		{#if !primary}
			<ViewSummaryPanel summary={folder?.summary ?? summary} {kindPlural} title={folder ? 'In this folder' : undefined} filters={folder ? [] : filters} />
		{:else}
		{@render detail(primarySlug)}

		<InspectorSection title="Dependencies">
			{#snippet meta()}<span>{upstream.length} up · {downstream.length} down</span>{/snippet}
			<div class="deps">
				<div>
					<div class="dep-head">Upstream</div>
					{#each upstream as model (model)}
						<!-- raw-button: a row of the dependency list, clickable as a whole to select that node -->
						<button class="dependency-row" onclick={() => onref(model)}>{model}</button>
					{:else}<span class="section-meta">None</span>{/each}
				</div>
				<div>
					<div class="dep-head">Downstream</div>
					{#each downstream as model (model)}
						<!-- raw-button: a row of the dependency list, clickable as a whole to select that node -->
						<button class="dependency-row" onclick={() => onref(model)}>{model}</button>
					{:else}<span class="section-meta">None</span>{/each}
				</div>
			</div>
		</InspectorSection>
		{@render after?.(primarySlug)}
		{/if}
	</div>
</aside>
</div>
{/if}

<style>
	.inspector-panel {
		height: 100%;
	}
	/* Phones: the details open as a sheet over the bottom of the graph, at full width, and can't be dragged wider. */
	@media (max-width: 767px) {
		.inspector-panel {
			position: absolute;
			z-index: 20;
			right: 0;
			bottom: 0;
			left: 0;
			width: auto !important;
			height: 55%;
			border-top: 1px solid var(--border);
			border-radius: var(--radius) var(--radius) 0 0;
			overflow: hidden;
			box-shadow: 0 -12px 32px rgba(0, 0, 0, 0.25);
		}
		.inspector-panel > aside {
			border-left: 0;
		}
		.sb-inspector-handle {
			display: none;
		}
	}
	/* inspector resize handle */
	.sb-inspector-handle::after {
		content: '';
		position: absolute;
		top: 0;
		bottom: 0;
		left: 50%;
		width: 1px;
		transform: translateX(-0.5px);
		background: transparent;
		transition: background 0.12s;
	}
	.sb-inspector-handle:hover::after,
	.sb-inspector-handle:active::after {
		background: var(--primary);
	}
	.insp-body :global(.check-row) {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 5px 0;
		border-bottom: 1px solid var(--border-subtle);
		font-size: 12.5px;
	}
	.insp-body :global(.check-row:last-child) {
		border-bottom: 0;
	}
	.insp-body :global(.check-row i) {
		width: 7px;
		height: 7px;
		flex: 0 0 7px;
		border-radius: 50%;
	}
	.insp-body :global(.check-row code) {
		font: 12px var(--font-mono);
	}
	.insp-body :global(.check-row span) {
		margin-left: auto;
		color: var(--muted-foreground);
		font-size: 11.5px;
	}
	.insp-body {
		display: flex;
		flex-direction: column;
		transition: opacity 120ms;
	}
	.insp-body :global(.mini-run) {
		display: grid;
		grid-template-columns: 8px 1fr auto;
		align-items: center;
		column-gap: 10px;
		padding: 7px 0;
		border-bottom: 1px solid var(--border-subtle);
		font-size: 12.5px;
	}
	.insp-body :global(.mini-run:last-child) {
		border-bottom: 0;
	}
	.insp-body :global(.mini-run:hover .mini-run-main b) {
		color: var(--primary);
	}
	.insp-body :global(.mini-run i) {
		width: 8px;
		height: 8px;
		border-radius: 50%;
	}
	.insp-body :global(.mini-run-main b) {
		margin-right: 8px;
		font-weight: 500;
	}
	.insp-body :global(.mini-run-main span),
	.insp-body :global(.mini-run-meta) {
		color: var(--muted-foreground);
	}
	.insp-body :global(.mini-run-meta) {
		font-size: 12px;
		font-variant-numeric: tabular-nums;
	}
	.insp-body :global(.mini-run em) {
		grid-column: 2 / 4;
		margin-top: 2px;
		overflow: hidden;
		color: var(--sb-error);
		font-size: 12px;
		font-style: normal;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	/* ---- inspector summary v2 ---- */
	.insp-body :global(.insp-description) {
		margin: 0;
		color: var(--muted-foreground);
		font-size: 13px;
		line-height: 1.5;
	}
	.insp-body :global(.section-meta) {
		color: var(--muted-foreground);
		font-size: 12px;
		font-weight: 400;
	}
	.insp-body :global(.section-link) {
		margin-left: auto;
	}
	.insp-body :global(.section-link) {
		border: 0;
		background: transparent;
		color: var(--primary);
		font-size: 12px;
	}
	.insp-body :global(.section-link:hover) {
		text-decoration: underline;
	}
	.insp-body :global(.status-top) {
		display: flex;
		align-items: center;
		gap: 10px;
		font-size: 12.5px;
	}
	.insp-body :global(.status-stats) {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(80px, 1fr));
		gap: 12px;
		margin-top: 14px;
	}
	.insp-body :global(.status-stats span) {
		display: block;
		color: var(--muted-foreground);
		font-size: 11.5px;
	}
	.insp-body :global(.status-stats b) {
		font-size: 16px;
		font-weight: 600;
		font-variant-numeric: tabular-nums;
	}
	.insp-body :global(.status-stats em) {
		margin-left: 6px;
		font-size: 11.5px;
		font-style: normal;
	}
	.insp-body :global(.status-stats em.up) {
		color: var(--sb-success);
	}
	.deps {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 16px;
	}
	.dependency-row {
		display: block;
		width: 100%;
		overflow: hidden;
		border: 0;
		background: transparent;
		font-size: 12.5px;
		text-align: left;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.deps .dependency-row {
		padding: 3px 0;
		color: var(--foreground);
	}
	.deps .dependency-row:hover {
		background: transparent;
		color: var(--primary);
	}
	.insp-body :global(.check-row span) {
		font-size: 11.5px;
	}
	/* ---- SQL viewer drawer + SQL tab outline ---- */
	@keyframes drawer-in {
		from {
			transform: translateX(24px);
			opacity: 0;
		}
	}
	/* ---- inspector v3: collapsible sections, key/value rows ---- */
	.insp-body :global(.kv) {
		margin: 12px 0 0;
	}
	:global(.insp-sec-body > .kv:first-child) {
		margin-top: 0;
	}
	.insp-body :global(.kv > div) {
		display: grid;
		grid-template-columns: 110px minmax(0, 1fr) auto;
		align-items: baseline;
		gap: 12px;
		padding: 6px 0;
		border-top: 1px solid var(--border-subtle);
		font-size: 12.5px;
	}
	.insp-body :global(.kv > div:first-child) {
		border-top: 0;
	}
	.insp-body :global(.kv dt) {
		overflow: hidden;
		color: var(--muted-foreground);
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.insp-body :global(.kv dd) {
		min-width: 0;
		margin: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.insp-body :global(.kv .mono) {
		font: 12px var(--font-mono);
	}
	.insp-body :global(.kv .fg) {
		color: var(--foreground);
	}
	.insp-body :global(.kv .muted),
	.insp-body :global(.muted) {
		color: var(--muted-foreground);
	}
	.insp-body :global(.kv .type) {
		text-align: right;
	}
	.insp-body :global(.kv:has(.type) > div) {
		grid-template-columns: 130px minmax(0, 1fr) auto;
	}
	.insp-body :global(.link) {
		color: var(--primary);
	}
	.insp-body :global(.link:hover) {
		text-decoration: underline;
	}
	.dep-head {
		margin-bottom: 4px;
		color: var(--muted-foreground);
		font-size: 12px;
	}
	.insp-body :global(.drift-hint) {
		display: flex;
		width: 100%;
		align-items: center;
		gap: 9px;
		margin-top: 12px;
		padding: 8px 10px;
		border: 1px solid color-mix(in srgb, var(--sb-stale) 35%, var(--border));
		border-radius: var(--radius);
		background: transparent;
		color: var(--foreground);
		font-size: 12.5px;
		text-align: left;
	}
	.insp-body :global(.drift-hint:hover) {
		background: var(--sb-hover);
	}
	.insp-body :global(.drift-hint svg) {
		flex: 0 0 auto;
		color: var(--sb-stale);
	}
	.insp-body :global(.drift-hint.upstream) {
		border-style: dashed;
	}
	.insp-body :global(.drift-hint.behind) {
		border-color: color-mix(in srgb, var(--sb-behind) 35%, var(--border));
	}
	.insp-body :global(.drift-hint.behind svg) {
		color: var(--sb-behind);
	}
	.insp-body :global(.drift-hint:disabled) {
		cursor: default;
	}
	.insp-body :global(.drift-hint:disabled:hover) {
		background: transparent;
	}
	.insp-body :global(.strip-wrap) {
		margin-top: 14px;
	}
	.insp-body :global(.loading-meta) {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		color: var(--muted-foreground);
		font-size: 12px;
	}
	.insp-body :global(.loading-meta .spin) {
		animation: spin 1s linear infinite;
	}
	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}
	.insp-body :global(.status-stats .stat-label) {
		width: 50%;
		height: 8px;
	}
	.insp-body :global(.status-stats .stat-value) {
		width: 40%;
		height: 16px;
		margin-top: 6px;
	}
	.insp-body :global(.strip-bar) {
		height: 14px;
		margin: 16px 0 14px;
	}
	@media (prefers-reduced-motion: reduce) {
		.insp-body :global(.loading-meta .spin) {
			animation: none;
		}
	}
	.insp-body :global(.status-top) {
		flex-wrap: wrap;
	}
	.insp-body :global(.drift-hint b) {
		font-weight: 600;
	}
	.insp-body :global(.drift-hint em) {
		margin-left: auto;
		color: var(--primary);
		font-style: normal;
		white-space: nowrap;
	}
</style>
