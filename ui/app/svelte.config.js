import adapter from '@sveltejs/adapter-static';

/** @type {import('@sveltejs/kit').Config} */
const config = {
	compilerOptions: {
		// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
		runes: ({ filename }) => (filename.split(/[/\\]/).includes('node_modules') ? undefined : true)
	},
	kit: {
		// The logos are the repository's own, the ones its README shows.
		alias: { $brand: '../../.github' },
		// A tab opened before a new build asks for files that build replaced. Checking for a new build
		// each minute makes the next click a full page load instead.
		version: { pollInterval: 60_000 },
		// A static build with client-side routing: `dgn server` serves the built files, and there is no
		// Node server. The served page carries this policy as a meta tag with the hash of SvelteKit's
		// start script; the server adds frame-ancestors, which a meta tag cannot set.
		csp: {
			mode: 'hash',
			directives: {
				'default-src': ['self'],
				// The selector parser is WebAssembly, which compiles only with 'wasm-unsafe-eval'.
				'script-src': ['self', 'wasm-unsafe-eval'],
				'style-src': ['self', 'unsafe-inline'],
				'img-src': ['self', 'data:'],
				'connect-src': ['self'],
				'object-src': ['none'],
				'base-uri': ['none'],
				'form-action': ['self']
			}
		},
		adapter: adapter({ fallback: 'index.html', pages: 'build', assets: 'build', precompress: false })
	}
};

export default config;
