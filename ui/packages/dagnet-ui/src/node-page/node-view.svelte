<script lang="ts" generics="T extends string">
	import type { Snippet } from 'svelte';
	import PageTabs from '@sqlstack/ui-kit/list/page-tabs.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import BreakableName from '@sqlstack/ui-kit/breakable-name.svelte';
	import StaleBadges from '../catalog/stale-badges.svelte';
	import { statusLabel } from '../catalog/build-status';
	import type { CatalogNode } from '../catalog/types';
	import { iconOf, type CatalogVocabulary } from '../catalog/vocabulary';
	import { shortName } from '../discovered-labels';

	// One node's page: its name, status and kind over the host's tabs. The host owns the tabs, which one is open
	// and what each draws, so a product adds its own (SQL, Drift, Warehouse) beside the shared ones.
	let {
		name,
		node,
		error = null,
		vocabulary,
		crumbs,
		meta = [],
		lineageHref,
		tabs,
		tab,
		onselect,
		fill = false,
		missing,
		body
	}: {
		/** The name the page was opened by, shown until the node is read. */
		name: string;
		/** Undefined while reading, null when the snapshot has no such node. */
		node: CatalogNode | null | undefined;
		error?: string | null;
		vocabulary: CatalogVocabulary;
		/** Links above the title, such as Catalog / Models. */
		crumbs: { label: string; href: string }[];
		/** Facts after the kind line, such as `Last built 3m ago`. */
		meta?: string[];
		lineageHref: string;
		tabs: { value: T; label: string }[];
		tab: T;
		onselect: (tab: T) => void;
		/** The open tab fills the page and scrolls itself, such as a graph or a code viewer. */
		fill?: boolean;
		/** What the page says when the snapshot has no such node. */
		missing: Snippet;
		body: Snippet<[T]>;
	} = $props();

	const Glyph = $derived(iconOf(vocabulary, node?.icon ?? 'default'));
	const status = $derived(node ? statusLabel(node, vocabulary.statuses) : null);
</script>

<div class="asset-page">
	<header class="asset-header">
		<nav class="crumbs">
			{#each crumbs as c, i (c.href)}{#if i}<span>/</span>{/if}<a href={c.href}>{c.label}</a>{/each}
		</nav>
		<div class="title-row">
			<Glyph size={18} strokeWidth={1.75} />
			<h2 title={name}><BreakableName text={shortName(node?.key ?? name)} /></h2>
			{#if node}
				{#if node.kind === 'source' && !vocabulary.statuses}
					<StatusLabel tone="var(--sb-text-faint)" label="External source" muted />
				{:else if status}
					<StatusLabel tone={status.tone} label={status.label} muted={node.status === 'not_built'} />
				{/if}
				{#if node.stale}<StaleBadges reasons={node.stale} />{/if}
			{/if}
			<div class="header-actions">
				<a class="btn-ghost" href={lineageHref}>View in lineage</a>
			</div>
		</div>
		{#if node}
			<div class="meta-row">
				<span>{node.kindLine}</span>{#if node.group}<span>{node.group}</span>{/if}
				{#each meta as m (m)}<span>{m}</span>{/each}
				<a class="btn-ghost phone-only" href={lineageHref}>View in lineage</a>
			</div>
		{/if}
		<div class="tabs"><PageTabs flush value={tab} {tabs} {onselect} /></div>
	</header>

	{#if error}
		<div class="msg err">Couldn't load {name}: {error}</div>
	{:else if node === null}
		<div class="msg">{@render missing()}</div>
	{/if}

	{#if node}
		<div class="asset-body" class:fill>{@render body(tab)}</div>
	{/if}
</div>

<style>
	.asset-page {
		display: flex;
		min-height: 0;
		flex: 1;
		flex-direction: column;
	}
	.asset-header {
		padding: 14px 24px 0;
		border-bottom: 1px solid var(--border);
	}
	.crumbs {
		display: flex;
		gap: 6px;
		color: var(--muted-foreground);
		font-size: 12.5px;
	}
	.crumbs a:hover {
		color: var(--foreground);
	}
	/* On a narrow screen the actions wrap onto their own line rather than squeezing the button. */
	.title-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 10px;
		margin-top: 8px;
	}
	.title-row :global(svg) {
		color: var(--muted-foreground);
	}
	.title-row h2 {
		min-width: 0;
		overflow-wrap: anywhere;
		margin: 0 6px 0 0;
		font-size: 20px;
		font-weight: 600;
		letter-spacing: -0.01em;
	}
	.header-actions {
		display: flex;
		gap: 6px;
		margin-left: auto;
	}
	.btn-ghost {
		height: 30px;
		padding: 0 12px;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		color: var(--foreground);
		font-size: 12.5px;
		line-height: 28px;
		white-space: nowrap;
	}
	.btn-ghost:hover {
		background: var(--sb-hover);
	}
	.meta-row {
		display: flex;
		gap: 12px;
		margin-top: 6px;
		color: var(--muted-foreground);
		font-size: 12.5px;
	}
	.tabs {
		margin-top: 10px;
	}
	.phone-only {
		display: none;
	}
	/* On a phone the button ends the meta line, so a long name never pushes it onto a row of its own. */
	@media (max-width: 767px) {
		.title-row .header-actions {
			display: none;
		}
		.meta-row {
			flex-wrap: wrap;
			align-items: center;
			row-gap: 8px;
		}
		.phone-only {
			display: block;
			margin-left: auto;
		}
	}
	.meta-row span + span::before {
		content: '·';
		margin-right: 12px;
		color: var(--sb-text-faint);
	}
	.asset-body {
		min-height: 0;
		flex: 1;
		overflow: auto;
	}
	.asset-body.fill {
		display: flex;
		overflow: hidden;
	}
	.asset-body.fill > :global(*) {
		min-width: 0;
		flex: 1;
	}
	.msg {
		padding: 14px 24px;
		color: var(--muted-foreground);
		font-size: 13px;
	}
	.err {
		color: var(--sb-error);
	}
</style>
