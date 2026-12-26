import { isAccessRefusal } from './api-errors';

// How a page's read rides out a server that fails for a moment. A failed read is tried again after 1, 2, then every
// 5 seconds while the page is open, and the page hears of the failure only once failures have lasted a few seconds;
// the next answer clears it. A refusal of the session or the person's access reaches the page at once, so access
// that went is never hidden. A read the caller says may only be early, such as a run just launched that the server
// can't find yet, is tried again the same way without counting as a failure.

/** The waits before each retry of a failed read, the last repeated. */
export const RETRY_DELAYS_MS = [1000, 2000, 5000] as const;
/** How long a read keeps failing before the page is told. */
export const SHOW_FAILURE_AFTER_MS = 6000;

/** The wait before retry number `attempt` (from 1). */
export function retryDelay(attempt: number): number {
	return RETRY_DELAYS_MS[Math.min(Math.max(attempt, 1), RETRY_DELAYS_MS.length) - 1];
}

export type RetriedRead = {
	/** Whether the last failure was one the caller said may only be early, such as a run not readable yet. */
	readonly pending: boolean;
	/** Stops retrying, as when the page closes. */
	stop(): void;
};

export type RetryOptions = {
	/** A failure that may only mean the thing isn't there yet: retried, and reported as pending rather than failed. */
	pending?: (error: unknown) => boolean;
	/** Asks the page's read again, after a failure the page was told of. */
	refresh: () => void;
	/** Waits; a test passes its own clock. */
	sleep?: (ms: number) => Promise<void>;
	now?: () => number;
	/** Called when `pending` changes, so a page can show it. */
	onpending?: (pending: boolean) => void;
};

const realSleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/**
 * `load`, tried again after each failure until it answers, a refusal comes, or failures have lasted
 * `SHOW_FAILURE_AFTER_MS`; then it rejects with the last error and asks `refresh` again after the next wait, so the
 * page reads on without needing a change signal. A call that a newer call replaced stops retrying.
 */
export function retried<A extends unknown[], T>(load: (...args: A) => Promise<T>, options: RetryOptions): ((...args: A) => Promise<T>) & RetriedRead {
	const sleep = options.sleep ?? realSleep;
	const now = options.now ?? Date.now;
	let calls = 0;
	let stopped = false;
	let pending = false;
	/** When failures started, kept across calls so a page told once stays told until an answer. */
	let failingSince: number | null = null;
	let attempts = 0;
	let refreshTimer: ReturnType<typeof setTimeout> | null = null;
	const setPending = (value: boolean) => {
		if (pending === value) return;
		pending = value;
		options.onpending?.(value);
	};
	const read = async (...args: A): Promise<T> => {
		const call = ++calls;
		if (refreshTimer) clearTimeout(refreshTimer);
		refreshTimer = null;
		for (;;) {
			try {
				const value = await load(...args);
				failingSince = null;
				attempts = 0;
				setPending(false);
				return value;
			} catch (error) {
				// A call a newer one replaced leaves the pending state to that newer call.
				if (call !== calls) throw error;
				if (stopped || isAccessRefusal(error)) {
					setPending(false);
					throw error;
				}
				attempts += 1;
				const early = options.pending?.(error) ?? false;
				setPending(early);
				if (!early) failingSince ??= now();
				if (!early && now() - failingSince! >= SHOW_FAILURE_AFTER_MS) {
					refreshTimer = setTimeout(() => !stopped && call === calls && options.refresh(), retryDelay(attempts));
					throw error;
				}
				await sleep(retryDelay(attempts));
				if (stopped || call !== calls) throw error;
			}
		}
	};
	return Object.assign(read, {
		get pending() {
			return pending;
		},
		stop() {
			stopped = true;
			if (refreshTimer) clearTimeout(refreshTimer);
			refreshTimer = null;
		}
	});
}
