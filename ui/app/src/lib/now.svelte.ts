/** The wall clock in ms, ticking every second while the component that asked is open. */
export function useNow(): { readonly value: number } {
	let value = $state(Date.now());
	$effect(() => {
		const tick = setInterval(() => (value = Date.now()), 1000);
		return () => clearInterval(tick);
	});
	return {
		get value() {
			return value;
		}
	};
}
