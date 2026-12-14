<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { setUnauthorizedHandler } from '$lib/api';
	import ToastHost from '$lib/components/ToastHost.svelte';
	import { session } from '$lib/session.svelte';
	import { theme } from '$lib/theme.svelte';
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();

	// Secret links (/s/<id>) are opened by people without an account.
	const isPublic = () => page.url.pathname === '/login' || page.url.pathname.startsWith('/s/');

	setUnauthorizedHandler(() => {
		session.set(false);
		if (!isPublic()) {
			void goto(`/login?next=${encodeURIComponent(page.url.pathname)}`, { replaceState: true });
		}
	});

	onMount(() => {
		theme.init();
		void session.check();
	});

	$effect(() => {
		if (!session.checked) return;
		const onLogin = page.url.pathname === '/login';
		if (!session.authenticated && !isPublic()) {
			void goto(`/login?next=${encodeURIComponent(page.url.pathname)}`, { replaceState: true });
		} else if (session.authenticated) {
			// The login page parks the deep link here across the Google round trip.
			const next = sessionStorage.getItem('note:next');
			sessionStorage.removeItem('note:next');
			if (next) void goto(next, { replaceState: true });
			else if (onLogin) void goto('/');
		}
	});
</script>

{#if !session.checked}
	<div class="grid min-h-dvh place-items-center bg-base-100">
		<div class="flex items-center gap-3 text-muted">
			<span class="inline-block h-2 w-2 animate-pulse rounded-full bg-brand"></span>
			<span class="font-mono text-xs tracking-wide uppercase">Opening notebook…</span>
		</div>
	</div>
{:else}
	{@render children()}
{/if}

<ToastHost />
