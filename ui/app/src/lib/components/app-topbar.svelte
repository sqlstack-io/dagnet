<script lang="ts">
	// The bar over every page, as SQLBuild's: where the pages read (location · target), whether they update live or how
	// the server stands, and what is deployed there (v3 · 2h ago). A page without a location to read, such as Status
	// before sign-in, shows only its title.
	import Topbar from '@sqlstack/dagnet-ui/shell/topbar.svelte';
	import { formatAgo } from '@sqlstack/ui-kit/time';
	import type { Snippet } from 'svelte';
	import { health, PRODUCT, to } from '$lib/app';
	import { readPublications } from '$lib/health';
	import { live, type LiveState } from '$lib/live.svelte';
	import { useNow } from '$lib/now.svelte';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { watchChanges } from '$lib/runs';

	let { title, subject = null, children, publications }: { title: string; subject?: string | null; children?: Snippet; publications?: ReturnType<typeof createResource<Awaited<ReturnType<typeof readPublications>>>> } = $props();

	const now = useNow();
	const history = createResource(readPublications, ['snapshot'], { scope: () => publications ? null : place.scope });
	// Listening keeps the scope's change feed open, so its state says whether pages update.
	$effect(() => {
		const scope = place.scope;
		if (scope) return watchChanges(scope, () => {});
	});

	const TONE: Record<LiveState, string> = { live: 'var(--sb-success)', connecting: 'var(--sb-text-faint)', reconnecting: 'var(--sb-warning)', offline: 'var(--sb-error)' };
	const LABEL: Record<LiveState, string> = { live: 'Live', connecting: 'Connecting', reconnecting: 'Reconnecting', offline: 'Offline' };
	const TITLE: Record<LiveState, string> = {
		live: 'Pages update as things change.',
		connecting: 'Connecting for live updates…',
		reconnecting: 'Lost the live connection; trying again. Pages may be behind.',
		offline: 'Not receiving live updates. Reload to read everything again.'
	};

	const where = $derived(place.current ? `${place.current.name} · ${place.current.target}` : null);
	const state = $derived(place.scope ? live.of(`${place.scope.locationId}/${place.scope.target}`) : null);
	/** The server's own health decides the label once read: Degraded or Unavailable outrank whether updates stream. */
	const serverState = $derived(health.status === 'degraded' || health.status === 'unavailable' ? health.status : null);
	const indicator = $derived.by(() => {
		if (serverState === 'unavailable') return { tone: 'var(--sb-error)', label: 'Unavailable', title: health.outage?.reason ?? 'The server is unavailable.', href: to('/status') };
		if (serverState === 'degraded') return { tone: 'var(--sb-warning)', label: 'Degraded', title: health.degraded.map((part) => `${part.name}: ${part.reason ?? 'degraded'}`).join('\n'), href: to('/status') };
		return state ? { tone: TONE[state], label: LABEL[state], title: TITLE[state], href: to('/status') } : null;
	});
	/** Live updates dropped while the server is up: the page may be behind, so the bar offers to read it again. */
	const dropped = $derived(!serverState && (state === 'reconnecting' || state === 'offline') ? {} : null);
	const deployed = $derived.by(() => {
		if (place.snapshot) return { text: `${place.snapshot.name} v${place.snapshot.generation}`, title: place.snapshot.snapshot_id ?? '' };
		const data = (publications ?? history).data;
		if (!place.scope || !data) return null;
		const s = data.served;
		if (!s) return { text: 'Not deployed', title: 'Nothing deployed to this location yet' };
		const commit = s.git_revision ? `commit ${s.git_revision}${s.git_dirty ? ' (with uncommitted changes)' : ''}${s.git_author ? ` by ${s.git_author}` : ''}` : 'not from a git commit';
		return { text: `v${s.generation} · ${formatAgo(s.published_at, now.value)}`, title: `Version ${s.generation}: ${commit} (snapshot ${s.snapshot_id}, generation ${s.generation})` };
	});
</script>

<Topbar product={PRODUCT} {title} {subject} {where} {indicator} {deployed} {dropped} {children} />
