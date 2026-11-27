// A self-hosted single-user app behind a login: all rendering happens in the
// browser, so the build is a static SPA and /api is proxied by the reverse proxy.
export const ssr = false;
export const prerender = false;
