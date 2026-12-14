// Production static server: SPA fallback + long-lived caching for hashed assets.
// Runs on Bun (no Node anywhere), as a non-root user in the slim image.
import { normalize, join, sep } from 'node:path';

const root = join(import.meta.dir, 'build');
const port = Number(process.env.PORT ?? 3000);
// Only set for the local compose stack, which has no Caddy in front. In
// production Caddy sends /api/* straight to note-api and never reaches this.
const apiOrigin = process.env.NOTE_API_ORIGIN ?? '';

async function proxyApi(request, url) {
	const target = new URL(url.pathname + url.search, apiOrigin);
	const headers = new Headers(request.headers);
	// Keep the browser's Host so note-api's Origin check compares like-for-like.
	headers.set('host', url.host);
	const init = { method: request.method, headers, redirect: 'manual' };
	if (request.method !== 'GET' && request.method !== 'HEAD') {
		init.body = await request.arrayBuffer();
	}
	const upstream = await fetch(target, init);
	return new Response(upstream.body, {
		status: upstream.status,
		headers: upstream.headers
	});
}

function headersFor(pathname) {
	// The page's own <meta> policy cannot forbid framing; these do.
	const headers = {
		'x-content-type-options': 'nosniff',
		'content-security-policy': "frame-ancestors 'none'",
		'x-frame-options': 'DENY'
	};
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
		if (apiOrigin && url.pathname.startsWith('/api/')) {
			try {
				return await proxyApi(req, url);
			} catch {
				return new Response('Bad Gateway', { status: 502 });
			}
		}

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
				return new Response(index, { headers: headersFor(pathname) });
			}
		}
		return new Response('Not Found', { status: 404 });
	}
});

console.log(`note-web listening on :${server.port}`);
