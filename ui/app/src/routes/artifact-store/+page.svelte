<script lang="ts">
	import FolderIcon from '@lucide/svelte/icons/folder';
	import CloudIcon from '@lucide/svelte/icons/cloud';
	import CopyButton from '@sqlstack/dagnet-ui/copy-button.svelte';
	import type { ServerSettingsWire } from '@sqlstack/dagnet-ui/settings';
	import { formatBytes } from '@sqlstack/ui-kit/counts';
	import { formatStamp } from '@sqlstack/ui-kit/time';
	import { readPublications } from '$lib/health';
	import { readAt } from '$lib/runs';
	import ConnectionList from '@sqlstack/dagnet-ui/connection-list.svelte';
	import Button from '@sqlstack/ui-kit/button/button.svelte';
	import KeyValues from '@sqlstack/ui-kit/key-values.svelte';
	import StatusLabel from '@sqlstack/ui-kit/list/status-label.svelte';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { checkTitle, checkWords, listArtifactStores, sourceRows, storeSubtitle } from '$lib/artifact-stores';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';

	// Refused reads are audited, so only an administrator asks.
	const admin = $derived(place.can('user.manage'));
	const stores = createResource(async () => (admin ? listArtifactStores() : []), [], { serverWide: true });
	const publications = createResource(readPublications, ['snapshot']);
	const retention = createResource(async () => admin ? (await readAt<ServerSettingsWire>('/api/admin/server')).retention.snapshots_kept : undefined, [], { serverWide: true });
	const now = useNow();
	const rows = $derived(
		(stores.data ?? []).map((s) => ({ connection: s, name: s.target, subtitle: storeSubtitle(s), failed: !s.reachable, total: 0, bad: 0, fullAt: null }))
	);
</script>

<Topbar title="Artifact Store" {publications} />

{#if !admin}
	<p class="refused">Only an administrator sees where the server keeps its files.</p>
{:else if rows.length === 1}
	{@const s = rows[0].connection}
	{@const path = s.kind === 's3' ? `s3://${s.bucket}/${s.prefix}` : s.prefix}
	{@const history = place.current?.target === s.target && !publications.error ? publications.data : undefined}
	<section class="store">
		<header>
			{#if s.kind === 's3'}<CloudIcon size={22} />{:else}<FolderIcon size={22} />{/if}
			<div><h2>{s.target}</h2>{storeSubtitle(s)}</div>
			<Button variant="outline" size="sm" disabled={stores.loading} onclick={() => stores.refresh()}>{stores.loading ? 'Checking…' : 'Check again'}</Button>
		</header>
		<div class="path"><code>{path}</code><CopyButton value={path} label="Copy store path" /></div>
		{#if stores.error || s.problem}<p role="alert">{stores.error ?? s.problem}</p>{/if}
		<dl>
			<div><dt>Last check</dt><dd title={checkTitle(s)}><StatusLabel tone={s.reachable ? 'var(--sb-success)' : 'var(--sb-error)'} label={checkWords(s, now.value)} /></dd></div>
			<div><dt>Response time</dt><dd>{s.check_ms} ms</dd></div>
			{#if s.kind === 'file' && s.available_bytes != null}<div><dt>Free on filesystem</dt><dd>{formatBytes(s.available_bytes)}</dd></div>{/if}
			{#if retention.data !== undefined && !retention.error}<div><dt>Versions kept per target</dt><dd>{retention.data ?? 'Until removed'}</dd></div>{/if}
		</dl>
		{#if history}
			<h3>{place.current?.name} · {s.target}</h3>
			<dl>
				{#if history.served}
					<div><dt>Serving</dt><dd>v{history.served.generation}</dd></div>
					<div><dt>Published</dt><dd>{formatStamp(history.served.published_at)}</dd></div>
				{/if}
				<div><dt>Recent publications{history.count === history.limit ? ` (up to ${history.limit})` : ''}</dt><dd>{history.count}</dd></div>
			</dl>
		{/if}
	</section>
{:else}
	<ConnectionList all={rows} resource={stores} now={now.value} label="Target" noun="artifact store" searchPlaceholder="Search targets">
		{#snippet check(s)}
			<span class="check" title={checkTitle(s)}>
				<StatusLabel tone={s.reachable ? 'var(--sb-success)' : 'var(--sb-error)'} label={checkWords(s, now.value)} />
				<span class="origin">on this page · {s.check_ms} ms</span>
			</span>
		{/snippet}
		{#snippet test()}
			<Button variant="outline" size="sm" disabled={stores.loading} onclick={() => stores.refresh()}>Check again</Button>
		{/snippet}
		{#snippet facts(s)}
			<KeyValues rows={sourceRows(s)} />
			{#if s.problem}<KeyValues rows={[{ label: 'Problem', value: s.problem, tone: 'var(--sb-error)' }]} />{/if}
		{/snippet}
	</ConnectionList>
{/if}

<style>
	.store { margin: 24px; max-width: 960px; border: 1px solid var(--panel-border); border-radius: var(--radius); box-shadow: var(--panel-shadow); background: var(--card); font-size: 13px; }
	header, .path { display: flex; align-items: center; gap: 12px; padding: 18px 20px; }
	header, dt { color: var(--muted-foreground); font-size: 12px; }
	header div { flex: 1; min-width: 0; overflow-wrap: anywhere; }
	h2, h3 { color: var(--foreground); font-size: 15px; font-weight: 600; }
	h3 { border-top: 1px solid var(--border); padding: 16px 20px 0; font-size: 13px; }
	.path { margin: 0 20px; padding: 10px 12px; background: var(--sb-hover); border-radius: var(--radius); }
	code { overflow-wrap: anywhere; flex: 1; min-width: 0; }
	p[role='alert'] { padding: 12px 20px 0; color: var(--sb-error); overflow-wrap: anywhere; }
	dl { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(165px, 100%), 1fr)); gap: 16px; padding: 18px 20px; }
	dd { margin-top: 5px; font-variant-numeric: tabular-nums; font-weight: 500; }
	.refused {
		padding: 24px;
		color: var(--muted-foreground);
		font-size: 13px;
	}
	.check {
		display: inline-flex;
		min-width: 0;
		flex-direction: column;
		gap: 1px;
		white-space: nowrap;
	}
	.origin {
		padding-left: 15px;
		color: var(--muted-foreground);
		font-size: 12px;
	}
</style>
