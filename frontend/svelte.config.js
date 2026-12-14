import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

/** @type {import('@sveltejs/kit').Config} */
const config = {
	preprocess: vitePreprocess(),
	kit: {
		// The app sits behind a login, so it is an SPA: no SSR, no prerendering.
		// `fallback` makes adapter-static emit index.html for client-side routes.
		adapter: adapter({ fallback: 'index.html', precompress: false, strict: false }),
		// Only this origin's own scripts run. Secret links keep their key in the
		// URL, so an injected script is the one thing that could read it. The
		// build is static, so the policy ships as a <meta> tag with a hash for
		// SvelteKit's inline bootstrap; server.js adds frame-ancestors, which a
		// <meta> policy cannot carry.
		csp: {
			mode: 'hash',
			directives: {
				'default-src': ['self'],
				'script-src': ['self'],
				// Tiptap and Svelte set inline styles.
				'style-src': ['self', 'unsafe-inline'],
				// Notes may embed images from other sites.
				'img-src': ['self', 'data:', 'blob:', 'https:'],
				'font-src': ['self', 'data:'],
				'connect-src': ['self'],
				'object-src': ['none'],
				'base-uri': ['self'],
				'form-action': ['self']
			}
		}
	}
};

export default config;
