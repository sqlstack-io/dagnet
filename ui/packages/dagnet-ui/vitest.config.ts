import { svelte } from '@sveltejs/vite-plugin-svelte';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

export default defineConfig({
	plugins: [svelte({ configFile: false })],
	ssr: { noExternal: true },
	test: {
		projects: [
			{ extends: true, resolve: { alias: { $lib: fileURLToPath(new URL('../../app/src/lib', import.meta.url)) } }, test: { name: 'node', include: ['packages/**/*.test.ts', 'app/src/**/*.test.ts'], exclude: ['packages/**/*.svelte.test.ts'] } },
			// Runes and effects run only as the browser compiles them, so a `.svelte.test.ts` gets the browser's build.
			{ extends: true, resolve: { conditions: ['browser'] }, test: { name: 'runes', include: ['packages/**/*.svelte.test.ts'], environment: './packages/dagnet-ui/client-environment.ts' } }
		]
	}
});
