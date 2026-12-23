import tailwindcss from '@tailwindcss/vite';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig, loadEnv } from 'vite';

// `DAGNET_SERVER_URL` proxies `/api` to a running `dgn server` during development.
export default defineConfig(({ mode }) => {
	const target = loadEnv(mode, process.cwd(), 'DAGNET_').DAGNET_SERVER_URL;
	return {
		plugins: [tailwindcss(), sveltekit()],
		// The logos sit outside the app, at the repository's root.
		server: { fs: { allow: ['../../.github'] }, proxy: target ? { '/api': { target } } : undefined }
	};
});
