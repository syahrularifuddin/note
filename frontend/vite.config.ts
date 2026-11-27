import tailwindcss from '@tailwindcss/vite';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [tailwindcss(), sveltekit()],
	server: {
		proxy: {
			// In production the reverse proxy sends /api/* straight to note-api.
			// changeOrigin stays false so the backend's Origin check sees the same
			// host as the browser.
			'/api': {
				target: 'http://localhost:8080',
				changeOrigin: false
			}
		}
	}
});
