<script lang="ts">
	import { onMount } from 'svelte';

	let api = $state('checking…');

	onMount(async () => {
		try {
			const res = await fetch('/api/hello', { credentials: 'include' });
			api = res.ok ? (await res.json()).message : `HTTP ${res.status}`;
		} catch {
			api = 'unreachable';
		}
	});
</script>

<main class="grid min-h-dvh place-items-center p-6">
	<div class="w-full max-w-md rounded-box border border-line bg-card p-8 shadow-soft">
		<p class="font-hand text-2xl leading-none text-brand">note</p>
		<h1 class="mt-3 font-display text-3xl font-bold tracking-tight">Hello from note-web</h1>
		<p class="mt-2 text-sm text-muted">
			The stack is wired up. API says: <span class="font-mono text-xs text-base-content">{api}</span>
		</p>
	</div>
</main>
