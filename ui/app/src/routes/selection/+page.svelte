<script lang="ts">
	import { page } from '$app/state';
	import { replaceState } from '$app/navigation';
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { plural } from '@sqlstack/ui-kit/counts';
	import Loading from '@sqlstack/ui-kit/loading.svelte';
	import { PRODUCT, to } from '$lib/app';
	import { createResource } from '$lib/resource.svelte';
	import { evaluate, readVocabulary, SELECTION_PAGE } from '$lib/selection';

	// The boxes keep what the person types; the read follows a moment after they stop, and the address keeps it to share.
	const start = { select: page.url.searchParams.get('select') ?? '', exclude: page.url.searchParams.get('exclude') ?? '' };
	let select = $state(start.select);
	let exclude = $state(start.exclude);
	let asked = $state(start);
	$effect(() => {
		const next = { select, exclude };
		if (next.select === asked.select && next.exclude === asked.exclude) return;
		const wait = setTimeout(() => {
			asked = next;
			const url = new URL(page.url);
			for (const [k, v] of Object.entries(next)) v.trim() ? url.searchParams.set(k, v.trim()) : url.searchParams.delete(k);
			replaceState(url, {});
		}, 250);
		return () => clearTimeout(wait);
	});

	const result = createResource((scope) => evaluate(scope, asked.select, asked.exclude), ['snapshot']);
	const vocabulary = createResource(readVocabulary, ['snapshot']);
	const shown = $derived(result.data ?? null);
	const add = (selector: string) => (select = select.trim() ? `${select.trim()} ${selector}` : selector);
	const href = (key: string) => `/nodes/${encodeURIComponent(key)}`;
</script>

<Topbar product={PRODUCT} title="Selection" />
<div class="flex min-h-0 flex-1 flex-col overflow-auto">
	<div class="form">
		<label>
			<span>Select</span>
			<input type="search" placeholder="Every node, or selectors such as orders+ tag:marts" bind:value={select} data-testid="select" spellcheck="false" />
		</label>
		<label>
			<span>Exclude</span>
			<input type="search" placeholder="Selectors to leave out" bind:value={exclude} data-testid="exclude" spellcheck="false" />
		</label>
		<p class="muted">The same selectors as <code>dgn build -s</code> and <code>--exclude</code>, against the current snapshot.</p>
		{#if vocabulary.data}
			<div class="hints">
				{#each vocabulary.data.tags as t (t.value)}<button type="button" class="chip" onclick={() => add(`tag:${t.value}`)}>tag:{t.value} <small>{t.count}</small></button>{/each}
				{#each vocabulary.data.kinds as k (k.value)}<button type="button" class="chip" onclick={() => add(`kind:${k.value}`)}>kind:{k.value} <small>{k.count}</small></button>{/each}
			</div>
		{/if}
	</div>

	<div class="result" data-testid="selection-result">
		{#if result.error}
			<p class="err">Couldn't evaluate the selection: {result.error}</p>
		{:else if !shown}
			<Loading />
		{:else if shown.error}
			<div class="problem">
				<b>{shown.error.message}</b>
				{#if shown.error.help}<p>{shown.error.help}</p>{/if}
				{#if shown.error.suggestions.length}<p>Did you mean {#each shown.error.suggestions as s, i (s)}{i ? ', ' : ''}<code>{s}</code>{/each}?</p>{/if}
			</div>
		{:else}
			<p class="count"><b>{plural(shown.count, 'node')}</b> selected{#if shown.count > shown.keys.length}, the first {SELECTION_PAGE} shown{/if}</p>
			<ul class="keys">
				{#each shown.keys as key (key)}<li><a href={to(href(key))}>{key}</a></li>{:else}<li class="muted">Nothing matches.</li>{/each}
			</ul>
		{/if}
	</div>
</div>

<style>
	.form {
		display: grid;
		gap: 10px;
		padding: 16px 24px;
		border-bottom: 1px solid var(--border);
		font-size: 12.5px;
	}
	label {
		display: grid;
		grid-template-columns: 70px minmax(0, 640px);
		align-items: center;
	}
	input {
		padding: 6px 10px;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: transparent;
		font: 12.5px var(--font-mono);
	}
	.hints {
		display: flex;
		flex-wrap: wrap;
		gap: 6px;
	}
	.chip {
		padding: 2px 8px;
		border: 1px solid var(--border);
		border-radius: 999px;
		font: 12px var(--font-mono);
	}
	.chip small,
	.muted {
		color: var(--muted-foreground);
	}
	.result {
		padding: 16px 24px;
		font-size: 13px;
	}
	.keys {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
		gap: 6px 16px;
		margin-top: 10px;
		font: 12px var(--font-mono);
	}
	.keys a {
		color: var(--primary);
	}
	.problem {
		padding: 10px 12px;
		border: 1px solid var(--sb-warning);
		border-radius: var(--radius);
	}
	.err {
		color: var(--sb-error);
	}
</style>
