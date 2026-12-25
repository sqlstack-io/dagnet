import { describe, expect, it } from 'vitest';
import { plural } from './counts';

describe('counts in words', () => {
	it('use the singular for exactly one and the plural otherwise', () => {
		expect(plural(1, 'run')).toBe('1 run');
		expect(plural(0, 'run')).toBe('0 runs');
		expect(plural(1204, 'node')).toBe('1,204 nodes');
		expect(plural(2, 'job or trigger', 'jobs and triggers')).toBe('2 jobs and triggers');
	});
});
