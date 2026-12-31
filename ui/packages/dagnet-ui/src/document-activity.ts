/** One visibility listener per document, shared by both hosts and their live views. */
const listeners = new Set<(hidden: boolean) => void>();
export const hidden = () => typeof document !== 'undefined' && document.hidden;

function changed() {
	for (const listener of [...listeners]) listener(hidden());
}

export function onVisibilityChange(listener: (hidden: boolean) => void): () => void {
	if (typeof document === 'undefined') return () => {};
	if (!listeners.size) document.addEventListener('visibilitychange', changed);
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
		if (!listeners.size) document.removeEventListener('visibilitychange', changed);
	};
}

/** Pause the timer itself. A missed deadline causes one tick, never a burst on return. */
export function visibleInterval(run: () => void, ms: number): () => void {
	let due = Date.now() + ms;
	let timer: ReturnType<typeof setTimeout>;
	function tick() {
		if (hidden()) return;
		due = Date.now() + ms;
		timer = setTimeout(tick, ms);
		run();
	}
	function schedule(paused: boolean) {
		clearTimeout(timer);
		if (!paused) timer = setTimeout(tick, Math.max(0, due - Date.now()));
	}
	schedule(hidden());
	const stop = onVisibilityChange(schedule);
	return () => {
		stop();
		clearTimeout(timer);
	};
}

/** Keep a warm stream for short absences. On reopening the server sends its initial `all`. */
export function visibleStream(open: () => () => void): () => void {
	let close: (() => void) | undefined;
	let timer: ReturnType<typeof setTimeout>;
	function update(paused: boolean) {
		clearTimeout(timer);
		if (!paused) close ??= open();
		else if (close) timer = setTimeout(() => {
			close?.();
			close = undefined;
		}, 60_000);
	}
	update(hidden());
	const stop = onVisibilityChange(update);
	return () => {
		stop();
		clearTimeout(timer);
		close?.();
	};
}
