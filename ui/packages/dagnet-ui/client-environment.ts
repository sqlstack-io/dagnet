// A Node test environment whose modules compile as the browser's do, so a `.svelte.test.ts` can run runes and effects.
import type { Environment } from 'vitest/environments';

export default {
	name: 'client',
	viteEnvironment: 'client',
	setup() {
		return { teardown() {} };
	}
} satisfies Environment;
