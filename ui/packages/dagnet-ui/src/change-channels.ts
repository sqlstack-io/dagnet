/** Whether a signal on `channel` should refresh a view listening to `topics`. */
export function channelMatches(channel: string, topics: readonly string[]): boolean {
	if (channel === 'all') return true;
	return topics.some((topic) => channel === topic || channel.startsWith(`${topic}:`));
}

/** Start afresh on each EventSource open. Keepalives expose a missing final change. */
export function changeSequence() {
	let last = 0;
	return (id: string): 'accept' | 'ignore' | 'reload' => {
		const next = /^1:([1-9]\d*)$/.exec(id);
		const sequence = Number(next?.[1]);
		if (!Number.isSafeInteger(sequence)) return 'reload';
		if (sequence <= last) return 'ignore';
		const gap = sequence !== last + 1;
		last = sequence;
		return gap ? 'reload' : 'accept';
	};
}
