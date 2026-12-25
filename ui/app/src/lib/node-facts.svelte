<script lang="ts">
	import InspectorSection from '@sqlstack/dagnet-ui/inspector-section.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import { statusLabel } from '@sqlstack/dagnet-ui/catalog/build-status';
	import { formatAgo, formatStamp } from '@sqlstack/ui-kit/time';
	import { to } from '$lib/app';
	import type { AssetCatalogNode } from '$lib/catalog';

	// A node's facts in Lineage's details panel: what the catalog already lists, so a click reads nothing more.
	let { node, now }: { node: AssetCatalogNode | undefined; now: number } = $props();
	const status = $derived(node ? statusLabel(node) : null);
</script>

{#if !node}
	<InspectorSection title="Last build"><p class="insp-description">This node is no longer in the project.</p></InspectorSection>
{:else}
	<InspectorSection title="Last build">
		{#snippet meta()}{#if node.runId}<a class="section-link" href={to(`/runs/${node.runId}`)}>View run →</a>{/if}{/snippet}
		<div class="status-top">{#if status}<StatusLabel tone={status.tone} label={status.label} muted={node.status === 'not_built'} />{/if}</div>
		<dl class="kv">
			<div><dt>Last built</dt><dd>{#if node.statusAt}<span title={formatStamp(node.statusAt)}>{formatAgo(node.statusAt, now)}</span>{:else}No build recorded{/if}</dd></div>
			<div><dt>Kind</dt><dd>{node.kindLine}</dd></div>
			{#if node.tags.length}<div><dt>Tags</dt><dd>{node.tags.join(', ')}</dd></div>{/if}
			{#if node.path}<div><dt>File</dt><dd class="mono">{node.path}</dd></div>{/if}
		</dl>
	</InspectorSection>
	{#if node.description}
		<InspectorSection title="Description"><p class="insp-description">{node.description}</p></InspectorSection>
	{/if}
	{#if node.columns.length}
		<InspectorSection title="Columns">
			{#snippet meta()}<a class="section-link" href={to(`/catalog/${encodeURIComponent(node.key)}?tab=columns`)}>All {node.columns.length} →</a>{/snippet}
			<dl class="kv">
				{#each node.columns.slice(0, 6) as c (c.name)}
					<div><dt class="mono fg">{c.name}</dt><dd class="muted">{c.description ?? ''}</dd><dd class="mono muted type">{c.type ?? ''}</dd></div>
				{/each}
			</dl>
		</InspectorSection>
	{/if}
{/if}
