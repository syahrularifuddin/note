// Production static server: SPA fallback + long-lived caching for hashed assets.
// Runs on Bun (no Node anywhere), as a non-root user in the slim image.
import { normalize, join, sep } from 'node:path';

const root = join(import.meta.dir, 'build');
const port = Number(process.env.PORT ?? 3000);

function headersFor(pathname) {
	const headers = { 'x-content-type-options': 'nosniff' };
	if (pathname.startsWith('/_app/immutable/') || pathname.startsWith('/fonts/')) {
		headers['cache-control'] = 'public, max-age=31536000, immutable';
	} else {
		headers['cache-control'] = 'no-cache';
	}
	return headers;
}

const server = Bun.serve({
	port,
	hostname: '0.0.0.0',
	async fetch(req) {
		const url = new URL(req.url);
		if (req.method !== 'GET' && req.method !== 'HEAD') {
			return new Response('Method Not Allowed', { status: 405 });
		}

		let pathname;
		try {
			pathname = decodeURIComponent(url.pathname);
		} catch {
			return new Response('Bad Request', { status: 400 });
		}
		if (pathname.includes('\0')) {
			return new Response('Bad Request', { status: 400 });
		}

		const candidate = normalize(join(root, pathname));
		const inside = candidate === root || candidate.startsWith(root + sep);
		if (inside && !pathname.endsWith('/')) {
			const file = Bun.file(candidate);
			if (await file.exists()) {
				return new Response(file, { headers: headersFor(pathname) });
			}
		}

		// Anything that looks like a client route gets index.html; a missing
		// file with an extension is a real 404.
		const last = pathname.split('/').pop() ?? '';
		if (!last.includes('.')) {
			const index = Bun.file(join(root, 'index.html'));
			if (await index.exists()) {
				return new Response(index, {
					headers: { 'cache-control': 'no-cache', 'x-content-type-options': 'nosniff' }
				});
			}
		}
		return new Response('Not Found', { status: 404 });
	}
});

console.log(`note-web listening on :${server.port}`);
