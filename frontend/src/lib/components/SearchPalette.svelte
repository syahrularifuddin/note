<script lang="ts">
	import { goto } from '$app/navigation';
	import { api } from '$lib/api';
	import { chrome } from '$lib/chrome.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { tree } from '$lib/tree.svelte';
	import type { SearchHit } from '$lib/types';

	let query = $state('');
	let hits = $state<SearchHit[]>([]);
	let active = $state(0);
	let loading = $state(false);
	let input = $state<HTMLInputElement>();
	let requestId = 0;
	let timer: ReturnType<typeof setTimeout> | null = null;

	$effect(() => {
		if (!chrome.searchOpen) return;
		query = '';
		active = 0;
		hits = [];
		loading = true;
		setTimeout(() => input?.focus(), 20);
		void load('');
		return () => {
			if (timer) clearTimeout(timer);
		};
	});

	async function load(value: string) {
		const id = ++requestId;
		loading = true;
		try {
			const results = await api.search(value, tree.workspaceId);
			if (id === requestId) {
				hits = results;
				active = 0;
			}
		} catch {
			if (id === requestId) hits = [];
		} finally {
			if (id === requestId) loading = false;
		}
	}

	function onInput() {
		if (timer) clearTimeout(timer);
		timer = setTimeout(() => void load(query.trim()), 140);
	}

	function close() {
		chrome.setSearchOpen(false);
	}

	function choose(hit: SearchHit | undefined) {
		if (!hit) return;
		close();
		void goto(`/p/${hit.id}`);
	}

	function onKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape') {
			event.preventDefault();
			close();
		} else if (event.key === 'ArrowDown') {
			event.preventDefault();
			active = Math.min(active + 1, hits.length - 1);
		} else if (event.key === 'ArrowUp') {
			event.preventDefault();
			active = Math.max(active - 1, 0);
		} else if (event.key === 'Enter') {
			event.preventDefault();
			choose(hits[active]);
		}
	}

	function segments(text: string) {
		const terms = query
			.trim()
			.split(/\s+/)
			.filter(Boolean)
			.map((term) => term.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
		if (!terms.length) return [{ text, match: false }];
		const regex = new RegExp(`(${terms.join('|')})`, 'gi');
		return text
			.split(regex)
			.filter((part) => part.length > 0)
			.map((part) => ({
				text: part,
				match: terms.some((term) => part.toLowerCase() === term.toLowerCase())
			}));
	}

	function breadcrumb(id: string) {
		return tree
			.ancestors(id)
			.map((page) => page.title || 'Untitled')
			.join(' / ');
	}
</script>

{#if chrome.searchOpen}
	<div class="fixed inset-0 z-[60] flex items-start justify-center px-3 pt-[12vh]">
		<button
			type="button"
			class="absolute inset-0 bg-terminal/30 backdrop-blur-[2px]"
			aria-label="Close search"
			onclick={close}
		></button>

		<div
			class="hs-menu relative w-full max-w-[620px] overflow-hidden p-0"
			role="dialog"
			aria-modal="true"
			aria-label="Search"
		>
			<div class="flex items-center gap-2.5 border-b border-line px-4">
				<Icon name="search" size={17} class="text-muted" />
				<input
					bind:this={input}
					bind:value={query}
					oninput={onInput}
					onkeydown={onKeydown}
					placeholder="Search pages and text…"
					class="w-full bg-transparent py-3.5 text-[15px] outline-none placeholder:text-muted"
					aria-label="Search query"
					data-testid="search-input"
				/>
				<kbd class="rounded border border-line px-1.5 py-0.5 font-mono text-[10px] text-muted">esc</kbd>
			</div>

			<div class="max-h-[52vh] overflow-y-auto p-1.5">
				{#if !query.trim()}
					<p class="px-2.5 pt-2 pb-1 font-mono text-[10px] uppercase tracking-wide text-muted">
						Recent pages
					</p>
				{/if}
				{#if loading && !hits.length}
					<p class="px-3 py-6 text-center text-sm text-muted">Searching…</p>
				{:else if !hits.length}
					<p class="px-3 py-6 text-center text-sm text-muted">Nothing found for “{query}”.</p>
				{/if}
				{#each hits as hit, index (hit.id)}
					<button
						type="button"
						class="flex w-full items-start gap-2.5 rounded-xl px-2.5 py-2 text-left {index ===
						active
							? 'bg-brand-soft'
							: 'hover:bg-base-200'}"
						onmouseenter={() => (active = index)}
						onclick={() => choose(hit)}
						data-testid="search-hit"
					>
						<span class="mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-lg bg-base-200 text-[13px]">
							{hit.icon ?? '📄'}
						</span>
						<span class="min-w-0 flex-1">
							<span class="flex items-baseline gap-2">
								<span class="truncate text-sm font-medium">{hit.title || 'Untitled'}</span>
								{#if breadcrumb(hit.id)}
									<span class="truncate font-mono text-[10px] text-muted">{breadcrumb(hit.id)}</span>
								{/if}
							</span>
							{#if hit.snippet}
								<span class="mt-0.5 line-clamp-2 block text-[12.5px] text-muted">
									{#each segments(hit.snippet) as segment}
										{#if segment.match}<mark class="rounded bg-brand-soft px-0.5 text-brand">{segment.text}</mark
											>{:else}{segment.text}{/if}
									{/each}
								</span>
							{/if}
						</span>
					</button>
				{/each}
			</div>

			<div class="flex items-center justify-between border-t border-line px-3 py-2 font-mono text-[10px] text-muted">
				<span>↑ ↓ navigate · ↵ open</span>
				<span>note.halosyahrul.com</span>
			</div>
		</div>
	</div>
{/if}
