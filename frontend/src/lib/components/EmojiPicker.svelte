<script lang="ts">
	import { onMount } from 'svelte';
	import { CALLOUT_EMOJIS } from '$lib/editor/extensions/callout';

	type Group = { name: string; slug: string; emojis: { emoji: string; name: string }[] };

	let { onPick, onClose }: { onPick: (emoji: string) => void; onClose: () => void } = $props();

	let groups = $state.raw<Group[]>([]);
	let status = $state<'loading' | 'ready' | 'failed'>('loading');
	let query = $state('');
	let searchEl: HTMLInputElement;
	let listEl: HTMLDivElement;

	const words = $derived(query.toLowerCase().split(/\s+/).filter(Boolean));
	const shown = $derived(
		words.length === 0
			? groups
			: groups
					.map((group) => ({
						...group,
						// The group name counts too, so "flag" or "food" finds the whole set.
						emojis: group.emojis.filter(({ name }) => {
							const text = `${name} ${group.name}`.toLowerCase();
							return words.every((word) => text.includes(word));
						})
					}))
					.filter((group) => group.emojis.length > 0)
	);

	onMount(() => {
		// Skipped on touch screens, where focus would open the on-screen keyboard.
		// preventScroll: the editor closes its popovers when the page scrolls.
		if (window.matchMedia('(hover: hover)').matches) searchEl.focus({ preventScroll: true });
		// Loaded on first open: the full set is about 30 kB gzipped.
		import('unicode-emoji-json/data-by-group.json').then(
			(module) => {
				groups = module.default;
				status = 'ready';
			},
			() => (status = 'failed')
		);
	});

	function jumpTo(slug: string) {
		const section = listEl.querySelector<HTMLElement>(`[data-group="${slug}"]`);
		// listEl is positioned, so offsetTop is relative to it. scrollIntoView
		// would also scroll the page behind the picker.
		if (section) listEl.scrollTop = section.offsetTop;
	}

	function onKeydown(event: KeyboardEvent) {
		if (event.key !== 'Escape') return;
		event.preventDefault();
		onClose();
	}
</script>

<svelte:window onkeydown={onKeydown} />

{#snippet choice(emoji: string, name: string)}
	<button type="button" class="hs-emoji-choice" title={name} aria-label={name} onclick={() => onPick(emoji)}>
		{emoji}
	</button>
{/snippet}

<input
	bind:this={searchEl}
	bind:value={query}
	type="search"
	placeholder="Search emoji"
	aria-label="Search emoji"
	class="focus-ring w-full rounded-lg bg-base-200 px-3 py-1.5 text-sm"
/>

{#if words.length === 0 && groups.length > 0}
	<div class="mt-1 flex justify-between">
		{#each groups as group (group.slug)}
			<button
				type="button"
				class="hs-emoji-choice"
				title={group.name}
				aria-label="Go to {group.name}"
				onclick={() => jumpTo(group.slug)}
			>
				{group.emojis[0].emoji}
			</button>
		{/each}
	</div>
{/if}

<div bind:this={listEl} class="relative mt-1 h-64 overflow-y-auto overscroll-contain">
	{#if words.length === 0}
		<p class="px-1 py-1 text-xs text-muted">Suggested</p>
		<div class="hs-emoji-grid">
			{#each CALLOUT_EMOJIS as emoji (emoji)}
				{@render choice(emoji, `Use ${emoji}`)}
			{/each}
		</div>
	{/if}
	{#each shown as group (group.slug)}
		<section data-group={group.slug} aria-label={group.name}>
			<p class="px-1 pb-1 pt-2 text-xs text-muted">{group.name}</p>
			<div class="hs-emoji-grid">
				{#each group.emojis as { emoji, name } (emoji)}
					{@render choice(emoji, name)}
				{/each}
			</div>
		</section>
	{/each}
	{#if status === 'loading'}
		<p class="px-1 py-2 text-xs text-muted">Loading more emoji…</p>
	{:else if status === 'failed'}
		<p class="px-1 py-2 text-xs text-muted">Could not load the full emoji set. Reload the page to try again.</p>
	{:else if shown.length === 0}
		<p class="px-1 py-2 text-xs text-muted">No emoji found</p>
	{/if}
</div>
