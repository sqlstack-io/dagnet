// What the Discovered page reads of `dgn server`: the discovered sets the current snapshot saved.
import type { components } from '@sqlstack/dagnet-ui/schema';
import { toDiscoveredSet, type DiscoveredSet } from '@sqlstack/dagnet-ui/discovered';
import { read } from '$lib/runs';
import { place } from '$lib/place.svelte';

type Scope = { locationId: string; target: string };

export type Discovered = { generation: number; publishedAt: string; sets: DiscoveredSet[] };

/** The current snapshot's sets, by name; null before the first publication. */
export async function readDiscovered(scope: Scope): Promise<Discovered | null> {
	if (place.snapshot) return null;
	const wire = await read<components['schemas']['DiscoveredReadback'] | null>(`/locations/${scope.locationId}/targets/${encodeURIComponent(scope.target)}/discovered`);
	if (!wire) return null;
	return { generation: wire.generation, publishedAt: wire.published_at, sets: wire.sets.map(toDiscoveredSet).sort((a, b) => a.name.localeCompare(b.name)) };
}
