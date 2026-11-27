<script lang="ts">
	import { onMount } from 'svelte';
	import { chrome } from '$lib/chrome.svelte';
	import SearchPalette from '$lib/components/SearchPalette.svelte';
	import Sidebar from '$lib/components/Sidebar.svelte';
	import TopBar from '$lib/components/TopBar.svelte';
	import TrashDialog from '$lib/components/TrashDialog.svelte';
	import { tree } from '$lib/tree.svelte';
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();

	function onKeydown(event: KeyboardEvent) {
		if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
			event.preventDefault();
			chrome.setSearchOpen(true);
		}
	}

	onMount(() => {
		window.addEventListener('keydown', onKeydown);
		if (!tree.loaded) void tree.refresh();
		return () => window.removeEventListener('keydown', onKeydown);
	});
</script>

<div class="flex h-dvh overflow-hidden bg-base-100">
	<Sidebar />
	<div class="flex min-w-0 flex-1 flex-col">
		<TopBar />
		<main class="min-h-0 flex-1 overflow-y-auto">
			{@render children()}
		</main>
	</div>
</div>

<SearchPalette />
<TrashDialog />
