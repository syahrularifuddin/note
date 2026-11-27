<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import type { SlashItem } from './slash-items';

	let {
		items,
		active,
		left,
		top,
		onPick,
		onHover
	}: {
		items: SlashItem[];
		active: number;
		left: number;
		top: number;
		onPick: (item: SlashItem) => void;
		onHover: (index: number) => void;
	} = $props();

	const clampedLeft = $derived(Math.max(8, Math.min(left, window.innerWidth - 278)));
	const clampedTop = $derived(Math.min(top, window.innerHeight - 360));
</script>

<div
	class="hs-menu fixed z-[55] w-[270px] overflow-hidden py-1"
	style:left="{clampedLeft}px"
	style:top="{clampedTop}px"
	role="listbox"
	aria-label="Blocks"
	data-editor-chrome
>
	{#if !items.length}
		<p class="px-3 py-3 font-mono text-[11px] text-muted">No matching blocks</p>
	{/if}
	{#each items as item, index (item.id)}
		<button
			type="button"
			role="option"
			aria-selected={index === active}
			class="flex w-full items-center gap-2.5 px-2 py-1.5 text-left text-sm {index === active
				? 'bg-base-200'
				: ''}"
			onmousedown={(event) => event.preventDefault()}
			onmousemove={() => onHover(index)}
			onclick={() => onPick(item)}
		>
			<span
				class="grid h-7 w-7 shrink-0 place-items-center rounded-lg border border-line bg-card text-muted"
			>
				<Icon name={item.icon} size={15} />
			</span>
			<span class="min-w-0 flex-1 truncate">{item.label}</span>
			{#if item.hint}
				<span class="font-mono text-[10px] text-muted">{item.hint}</span>
			{/if}
		</button>
	{/each}
</div>
