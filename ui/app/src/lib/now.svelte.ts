import { visibleInterval } from '@sqlstack/dagnet-ui/document-activity';

/** The wall clock in ms, ticking every second while the component that asked is open. */
export function useNow(): { readonly value: number } {
	let value = $state(Date.now());
	$effect(() => visibleInterval(() => (value = Date.now()), 1000));
	return {
		get value() {
			return value;
		}
	};
}
