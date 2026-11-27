import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

/** @type {import('@sveltejs/kit').Config} */
const config = {
	preprocess: vitePreprocess(),
	kit: {
		// The app sits behind a login, so it is an SPA: no SSR, no prerendering.
		// `fallback` makes adapter-static emit index.html for client-side routes.
		adapter: adapter({ fallback: 'index.html', precompress: false, strict: false })
	}
};

export default config;
