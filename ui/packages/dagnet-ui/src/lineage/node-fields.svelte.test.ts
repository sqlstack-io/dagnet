import { expect, it, vi } from 'vitest';
import { NODE_FIELDS, nodeFields } from './node-fields.svelte';

it('uses the host defaults for missing preferences and reset, without limiting the picker', () => {
	const shown = () => NODE_FIELDS.filter(({ key }) => nodeFields.value[key]).map(({ key }) => key);
	expect(shown()).toEqual(['status', 'checks', 'lastBuilt', 'kind', 'jobConcurrencyLimits', 'tags']);
	const setItem = vi.fn();
	vi.stubGlobal('localStorage', { getItem: () => '{"status":false,"tags":true}', setItem });
	try {
		nodeFields.setDefaults(['status', 'checks', 'lastBuilt']);
		expect(shown()).toEqual(['checks', 'lastBuilt', 'tags']);
		expect(setItem).not.toHaveBeenCalled();
		nodeFields.toggle('jobConcurrencyLimits');
		expect(shown()).toContain('jobConcurrencyLimits');
		nodeFields.reset();
		expect(shown()).toEqual(['status', 'checks', 'lastBuilt']);
	} finally {
		vi.unstubAllGlobals();
	}
});
