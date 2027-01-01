<script lang="ts">
	import type { Snippet } from 'svelte';
	import SearchIcon from '@lucide/svelte/icons/search';
	import XIcon from '@lucide/svelte/icons/x';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import { plural } from '@sqlstack/ui-kit/counts';
	import { WINDOW_ABOVE } from '@sqlstack/ui-kit/list/table-columns';

	type Group = { title: string; keys: string[] };
	let { groups, name, href, action, detail, details }: {
		groups: Group[];
		name: (key: string) => string;
		href: (key: string) => string;
		action: (key: string) => string;
		detail: (key: string) => string;
		details?: Snippet<[string]>;
	} = $props();
	let selected = $state('');
	let filters = $state<Record<string, string>>({});
	let open = $state<Record<string, boolean>>({});
	let limit = $state(WINDOW_ABOVE);
	const group = $derived(groups.find((g) => g.title === selected) ?? groups[0]);
	const filter = $derived(group ? filters[group.title] ?? '' : '');
	const query = $derived(filter.trim().toLowerCase());
	const rows = $derived(query ? group.keys.filter((key) => name(key).toLowerCase().includes(query)) : group?.keys ?? []);
</script>

{#if group}
	<div class="plan-browser">
		<nav class="index" aria-label="Plan sections">
			<div class="heading" data-testid="index-will-run">Will run<b>{groups.reduce((n, g) => n + g.keys.length, 0).toLocaleString()}</b></div>
			{#each groups as g (g.title)}
				<!-- raw-button: a table-of-contents entry with the selected section highlighted -->
				<button class="entry" class:selected={g === group} aria-current={g === group ? 'true' : undefined} onclick={() => { selected = g.title; limit = WINDOW_ABOVE; }}>
					<span>{g.title}</span><span class="count">{g.keys.length.toLocaleString()}</span>
				</button>
			{/each}
		</nav>
		<section class="pane">
			<header><h3>{group.title} <span class="count">{plural(group.keys.length, 'node')}</span></h3></header>
			<label class="filter">
				<SearchIcon size={13} />
				<input bind:value={filters[group.title]} placeholder="Filter {group.title.toLowerCase()}" aria-label="Filter {group.title.toLowerCase()}" />
				{#if filter}<Button variant="ghost" size="icon-xs" onclick={() => (filters[group.title] = '')} aria-label="Clear the filter"><XIcon /></Button>{/if}
			</label>
			{#each rows.slice(0, limit) as key (key)}
				<div class="plan-row">
					<div class="row">
						<a class="name" href={href(key)} title={name(key)}>{name(key)}</a>
						<span class="action" title={action(key)}>{action(key)}</span>
						<span class="detail">{detail(key)}{#if details}{detail(key) ? ' · ' : ''}<Button variant="link" size="inline" class="text-[11.5px]" aria-expanded={!!open[key]} onclick={() => (open[key] = !open[key])}>{open[key] ? 'hide details' : 'details'}</Button>{/if}</span>
					</div>
					{#if details && open[key]}{@render details(key)}{/if}
				</div>
			{:else}
				<p>No nodes match “{filter.trim()}”.</p>
			{/each}
			{#if rows.length > limit}
				<Button variant="outline" size="sm" onclick={() => (limit += WINDOW_ABOVE)}>Show more · {plural(rows.length - limit, 'node')} not shown</Button>
			{/if}
		</section>
	</div>
{:else}
	<p>No nodes selected.</p>
{/if}
<style>
	/* The pane stops at 1,100 px, as wide lines read badly; the page's toolbar ends with it. */
	.plan-browser {
		display: grid;
		max-width: calc(230px + 24px + 1100px);
		grid-template-columns: 230px minmax(0, 1fr);
		gap: 24px;
		align-items: start;
		font-size: 12.5px;
	}
	.index {
		position: sticky;
		top: 0;
		display: flex;
		flex-direction: column;
		gap: 1px;
	}
	/* At phone width the pane goes under its index, at the full width. */
	@media (max-width: 767px) {
		.plan-browser {
			grid-template-columns: minmax(0, 1fr);
		}
		.index {
			position: static;
		}
	}
	.heading {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		margin: 2px 0 3px;
		padding: 0 8px 0 10px;
		color: var(--muted-foreground);
		font-size: 11px;
		font-weight: 600;
		letter-spacing: 0.04em;
		text-transform: uppercase;
	}
	.heading b {
		color: var(--foreground);
		font-size: 13px;
		font-variant-numeric: tabular-nums;
		letter-spacing: 0;
	}
	.entry {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 8px;
		padding: 5px 8px;
		border-left: 2px solid transparent;
		border-radius: var(--radius);
		color: var(--muted-foreground);
		cursor: pointer;
		text-align: left;
	}
	.entry:hover {
		background: var(--sb-hover);
		color: var(--foreground);
	}
	.entry.selected {
		border-left-color: var(--primary);
		background: color-mix(in srgb, var(--primary) 12%, transparent);
		color: var(--foreground);
		font-weight: 500;
	}
	.count {
		color: var(--sb-text-faint);
		font-variant-numeric: tabular-nums;
		font-weight: 400;
	}
	.pane {
		display: flex;
		min-width: 0;
		flex-direction: column;
	}
	h3 {
		margin: 0;
		font-size: 14px;
		font-weight: 600;
	}
	header {
		margin-bottom: 10px;
	}
	.filter {
		display: flex;
		max-width: 320px;
		height: 28px;
		align-items: center;
		gap: 7px;
		margin-bottom: 8px;
		padding: 0 8px;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: var(--background);
		color: var(--sb-text-faint);
	}
	.filter:focus-within {
		border-color: color-mix(in srgb, var(--primary) 55%, var(--border));
	}
	.filter input {
		min-width: 0;
		flex: 1;
		border: 0;
		outline: 0;
		background: transparent;
		color: var(--foreground);
		font-size: 12.5px;
	}
	.plan-row {
		padding: 4px 0;
		border-bottom: 1px solid var(--border-subtle);
	}
	.row {
		display: grid;
		grid-template-columns: minmax(0, 2.2fr) minmax(0, 1fr) minmax(0, 2.4fr);
		gap: 12px;
		align-items: baseline;
	}
	.name {
		overflow: hidden;
		color: var(--foreground);
		font-family: var(--font-mono);
		font-size: 11.5px;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	a.name:hover {
		color: var(--primary);
	}
	.action {
		overflow: hidden;
		color: var(--muted-foreground);
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.detail {
		color: var(--muted-foreground);
		font-size: 12px;
	}
	/* At phone width a row's detail goes under its name, so its action keeps its whole text. */
	@media (max-width: 767px) {
		.row {
			grid-template-columns: minmax(0, 1fr) auto;
			gap: 2px 12px;
		}
		.row .detail {
			grid-column: 1 / -1;
		}
		.row .detail:empty {
			display: none;
		}
	}
</style>
