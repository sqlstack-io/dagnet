// Whether each scope's change feed is connected, so the top bar can say whether pages update as things change.

/** As SQLBuild's top bar names them: connecting until the feed first opens, reconnecting while it retries, offline once it gave up. */
export type LiveState = 'connecting' | 'live' | 'reconnecting' | 'offline';

class Live {
	#states = $state<Record<string, LiveState>>({});

	/** The scope's feed, by `locationId/target`; connecting until it reports. */
	of(key: string): LiveState {
		return this.#states[key] ?? 'connecting';
	}

	set(key: string, state: LiveState) {
		this.#states[key] = state;
	}
}

export const live = new Live();
