<script lang="ts">
	import { page } from '$app/state';
	import AuditLog from '@sqlstack/dagnet-ui/audit-log.svelte';
	import CopyButton from '@sqlstack/dagnet-ui/copy-button.svelte';
	import type { AuditOutcome } from '@sqlstack/dagnet-ui/audit';
	import { scopeWords } from '@sqlstack/dagnet-ui/access';
	import Topbar from '$lib/components/app-topbar.svelte';
	import { PRODUCT } from '$lib/app';
	import NoAccess from '@sqlstack/dagnet-ui/no-access.svelte';
	import { useNow } from '$lib/now.svelte';
	import { auditActionLabel } from '$lib/permissions';
	import { place } from '$lib/place.svelte';
	import { createResource } from '$lib/resource.svelte';
	import { locationKey, listAuditEntries } from '$lib/settings';

	let actor = $state(page.url.searchParams.get('actor') ?? '');
	let action = $state('');
	let outcome = $state<AuditOutcome | 'any'>('any');
	let evidenceOnly = $state(false);
	const allowed = $derived(place.can('audit.view'));
	const now = useNow();

	// The server sends no audit changes, so the log reads again when its filters change or the person refreshes.
	const entries = createResource(
		() => (allowed ? listAuditEntries({ actor: actor || undefined, action: action || undefined, outcome: outcome === 'any' ? undefined : outcome, evidenceOnly, limit: 500 }) : Promise.resolve([])),
		[],
		{ serverWide: true }
	);
	// Unfiltered once, for the actor list.
	const everyone = createResource(() => (allowed ? listAuditEntries({ limit: 500 }) : Promise.resolve([])), [], { serverWide: true });
	const locations = $derived(place.choices.map((l) => ({ id: locationKey({ locationId: l.location_id, target: l.target }), name: l.name })));
</script>

<Topbar title="Audit log" />
{#if allowed}
	<AuditLog {entries} {everyone} bind:actor bind:action bind:outcome bind:evidenceOnly now={now.value} {auditActionLabel} scopeLabel={(scope) => scopeWords(scope.locationId, locations)}>
		{#snippet copyDecision(id: string)}<CopyButton value={id} label="Copy decision ID" />{/snippet}
	</AuditLog>
{:else}
	<NoAccess what="the audit log" requires="audit.view" label={auditActionLabel} />
{/if}
