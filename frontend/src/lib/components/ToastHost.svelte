<script lang="ts">
	import { onMount } from 'svelte';
	import { toasts, type ToastEvent } from '$lib/events';

	let items = $state<(ToastEvent & { id: number })[]>([]);
	let nextId = 0;

	onMount(() =>
		toasts.on((event) => {
			const id = nextId++;
			items = [...items, { ...event, id }];
			setTimeout(() => {
				items = items.filter((item) => item.id !== id);
			}, 4000);
		})
	);
</script>

<div class="pointer-events-none fixed bottom-5 left-1/2 z-[80] flex -translate-x-1/2 flex-col items-center gap-2">
	{#each items as item (item.id)}
		<div
			class="hs-menu pointer-events-auto max-w-sm px-4 py-2.5 text-sm"
			class:text-rose={item.kind === 'error'}
			role="status"
		>
			{item.message}
		</div>
	{/each}
</div>
