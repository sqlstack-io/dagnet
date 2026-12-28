import { person } from '$lib/person.svelte';
import type { components } from '@sqlstack/dagnet-ui/schema';

/** Where this browser remembers the location the person last chose. */
const KEY = 'dgn-location';

/** The location target the pages read: the one the person chose, else the first they may view. */
class Place {
	#chosen = $state<string | null>(typeof localStorage === 'undefined' ? null : localStorage.getItem(KEY));
	/** Every location target the person may view, ordered by location name. */
	readonly choices = $derived(person.bootstrap?.access.locations ?? []);
	readonly current = $derived(this.choices.find((l) => l.location_id === this.#chosen) ?? this.choices[0] ?? null);
	/** The scope the run reads take; `dgn server` serves one target per location. */
	readonly scope = $derived(this.current ? { locationId: this.current.location_id, target: this.current.target } : null);

	/** Whether the person may take `action` here: held outside any one location, or at the chosen one. Each request still checks its own access. */
	can(action: string): boolean {
		return [...(person.bootstrap?.access.actions ?? []), ...(this.current?.actions ?? [])].includes(action as never);
	}

	/** Never restore a branch view on a new visit or carry it to another location. */
	snapshot = $state.raw<components['schemas']['SnapshotChoice'] | null>(null);

	choose(locationId: string, snapshot: typeof this.snapshot = null) {
		this.snapshot = snapshot;
		this.#chosen = locationId;
		localStorage.setItem(KEY, locationId);
	}
}

export const place = new Place();
