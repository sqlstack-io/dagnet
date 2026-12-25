<script lang="ts" generics="T extends string">
	import type { Snippet } from 'svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import BreakableName from '@sqlstack/ui-kit/breakable-name.svelte';
	import CopyButton from '../copy-button.svelte';
	import PanelDivider from '../lineage/panel-divider.svelte';
	import { createPanelWidth } from '../lineage/panel-width.svelte';
	import { plural } from '@sqlstack/ui-kit/counts';
	import { checkOutcomeLabel, checkOutcomeTone } from '../checks';
	import type { CatalogNode } from '../catalog/types';
	import type { NodeCheck, NodeColumn } from './types';

	// A node's Overview tab: its description, the host's status card and sections, its checks, first columns and
	// neighbours, and a Definition rail with its tags and jobs. The host adds rows to the rail's Definition
	// (`definition`) and sections under it (`rail`).
	let {
		node,
		downstream,
		columns,
		checks,
		nodeHref,
		onTab,
		panel,
		sections,
		definition,
		jobs = null,
		jobHref,
		rail
	}: {
		node: CatalogNode;
		downstream: string[];
		columns: NodeColumn[];
		checks: NodeCheck[];
		nodeHref: (key: string) => string;
		/** Opens another tab: `columns` or `checks`. */
		onTab: (tab: T) => void;
		/** The status card, usually `node-status-panel`. */
		panel: Snippet;
		/** After the status card, such as a code preview. */
		sections?: Snippet;
		/** More `<div><dt/><dd/></div>` rows after Kind, Group and Path. */
		definition?: Snippet<[typeof identifier]>;
		/** The jobs whose selection holds the node, each with how many triggers start it; null leaves the section out. */
		jobs?: { key: string; kind: 'job' | 'job_group'; triggerIds: string[] }[] | null;
		jobHref?: (key: string) => string;
		rail?: Snippet;
	} = $props();

	let railEl = $state<HTMLElement>();
	const railWidth = createPanelWidth('catalog-definition', 260, 640);
	const passing = $derived(checks.filter((c) => c.outcome === 'pass').length);
</script>

<div class="overview" style:--rail-width={railWidth.width === null ? null : `${railWidth.width}px`} class:resizing={railWidth.dragging}>
	<main class="overview-main">
		{#if node.description}<p class="description">{node.description}</p>{/if}
		{@render panel()}
		{@render sections?.()}

		{#if checks.length}
			<section class="section">
				<div class="section-head"><h3>Checks</h3><Button variant="link" size="inline" class="ml-auto text-[12.5px]" onclick={() => onTab('checks' as T)}>{passing} of {checks.length} passing →</Button></div>
				<div class="rows">
					{#each checks as c (c.key)}
						<a class="row" href={c.href ?? undefined}>
							{#if c.outcome}<StatusLabel tone={checkOutcomeTone[c.outcome]} label={checkOutcomeLabel[c.outcome]} />{:else}<StatusLabel tone="var(--sb-text-faint)" label="Not checked yet" muted />{/if}
							<code>{c.name}</code>
							{#if c.scope || c.severity}<span class="muted ml-auto" title={c.scope?.help}>{[c.scope?.label, c.severity].filter(Boolean).join(' · ')}</span>{/if}
						</a>
					{/each}
				</div>
			</section>
		{/if}

		{#if columns.length}
			<section class="section">
				<div class="section-head"><h3>Columns</h3><Button variant="link" size="inline" class="ml-auto text-[12.5px]" onclick={() => onTab('columns' as T)}>All {columns.length} →</Button></div>
				<div class="rows">
					{#each columns.slice(0, 5) as c (c.name)}
						<div class="row"><code>{c.name}</code><span class="muted">{c.description}</span><code class="muted ml-auto">{c.type ?? ''}</code></div>
					{/each}
				</div>
			</section>
		{/if}

		<section class="section deps">
			<div>
				<h3>Upstream <span>{node.upstream.length}</span></h3>
				{#each node.upstream as u (u)}<a href={nodeHref(u)}>{u}</a>{:else}<span class="muted">None</span>{/each}
			</div>
			<div>
				<h3>Downstream <span>{downstream.length}</span></h3>
				{#each downstream as d (d)}<a href={nodeHref(d)}>{d}</a>{:else}<span class="muted">None</span>{/each}
			</div>
		</section>
	</main>

	<aside class="overview-rail" bind:this={railEl}>
		<PanelDivider width={railWidth} panel={() => railEl} edge="left" label="Resize the definition panel" />
		<section>
			<h3>Definition</h3>
			<dl>
				<div><dt>Kind</dt><dd>{node.kindLine}</dd></div>
				{#if node.group}<div><dt>Group</dt><dd>{node.group}</dd></div>{/if}
				{#if node.path}{@render identifier('Path', node.path, '/')}{/if}
				{@render definition?.(identifier)}
			</dl>
		</section>
		{#if node.tags.length}
			<section>
				<h3>Tags</h3>
				<div class="tags">{#each node.tags as t (t)}<span class="sb-tag">{t}</span>{/each}</div>
			</section>
		{/if}
		{#if jobs}
			<section>
				<h3>Jobs</h3>
				{#each jobs as j (j.key)}
					<a class="job-row" href={jobHref?.(j.key)}><span><BreakableName text={j.key} /></span><small>{j.kind === 'job_group' ? 'job group' : 'job'}{j.triggerIds.length ? ` · ${plural(j.triggerIds.length, 'trigger')}` : ' · manual'}</small></a>
				{:else}
					<p class="muted">No jobs.</p>
				{/each}
			</section>
		{/if}
		{@render rail?.()}
	</aside>
</div>

<!-- A path or relation on a line of its own under its label, with a copy button. It wraps after a `joint`, a
     path's `/` or a relation's `.`, before it wraps inside a part. -->
{#snippet identifier(label: string, value: string, joint: string)}
	{@const parts = value.split(joint)}
	<div class="identifier">
		<dt>{label}</dt>
		<dd class="mono"><span>{#each parts as part, i (i)}<span class="part"><BreakableName text={i < parts.length - 1 ? part + joint : part} /></span>{/each}</span><CopyButton {value} label="Copy {label.toLowerCase()}" showValue={false} /></dd>
	</div>
{/snippet}

<style>
	/* The rail grows with the window until someone drags its divider, which sets --rail-width. */
	.overview { display: grid; grid-template-columns: minmax(0, 1fr) var(--rail-width, clamp(260px, 26vw, 460px)); min-height: 100%; }
	.overview.resizing { user-select: none; }
	.overview-main { min-width: 0; padding: 20px 24px 48px; }
	.section { margin-top: 24px; }
	.section h3, .overview-rail h3 { margin: 0 0 8px; font-size: 13px; font-weight: 600; }
	.section h3 span { color: var(--muted-foreground); font-weight: 400; }
	.section-head { display: flex; align-items: baseline; margin-bottom: 8px; }
	.section-head h3 { margin: 0; }
	.description { max-width: 88ch; margin: 0 0 16px; font-size: 14px; line-height: 1.55; }
	.rows { border: 1px solid var(--border); border-radius: var(--radius); }
	.row { display: flex; align-items: center; gap: 14px; padding: 9px 14px; border-bottom: 1px solid var(--border); font-size: 12.5px; }
	a.row[href]:hover { background: var(--sb-hover); }
	.row:last-child { border-bottom: 0; }
	.row code { font: 12px var(--font-mono); }
	.muted { color: var(--muted-foreground); }
	.ml-auto { margin-left: auto; }
	.tags { display: flex; flex-wrap: wrap; gap: 4px; }
	.job-row { display: flex; flex-wrap: wrap; align-items: baseline; column-gap: 12px; padding: 4px 0; }
	.job-row span { min-width: 0; color: var(--primary); }
	.job-row small { margin-left: auto; color: var(--muted-foreground); font-size: 12px; white-space: nowrap; }
	.deps { display: grid; grid-template-columns: 1fr 1fr; gap: 24px; }
	.deps a, .deps .muted { display: block; padding: 3px 0; font-size: 12.5px; }
	.deps a { color: var(--primary); }
	.deps a:hover { text-decoration: underline; }
	.overview-rail { position: relative; min-width: 0; padding: 20px; border-left: 1px solid var(--border); font-size: 12.5px; }
	.overview-rail :global(section + section) { margin-top: 22px; }
	.overview-rail dl { margin: 0; }
	.overview-rail :global(dl > div) { display: flex; gap: 12px; padding: 5px 0; }
	.overview-rail :global(dt) { flex: 0 0 auto; color: var(--muted-foreground); }
	.overview-rail :global(dd) { margin: 0 0 0 auto; min-width: 0; text-align: right; }
	.overview-rail :global(.identifier) { flex-direction: column; gap: 2px; }
	.overview-rail :global(.identifier dd) { display: flex; align-items: flex-start; gap: 6px; margin: 0; text-align: left; line-height: 20px; }
	.overview-rail :global(.identifier dd > span) { min-width: 0; }
	.overview-rail :global(.identifier .part) { display: inline-block; max-width: 100%; }
	.overview-rail :global(dd .copy) { vertical-align: middle; }
	.overview-rail :global(.mono) { font: 12px var(--font-mono); }
	/* At phone width the rail goes under the main column and the neighbours stack. */
	@media (max-width: 767px) {
		.overview { grid-template-columns: minmax(0, 1fr); }
		.overview-main { padding: 16px 16px 24px; }
		.overview-rail { padding: 16px; border-top: 1px solid var(--border); border-left: 0; }
		.overview-rail :global(.divider) { display: none; }
		.deps { grid-template-columns: minmax(0, 1fr); }
		.deps a { overflow-wrap: anywhere; }
	}
</style>
