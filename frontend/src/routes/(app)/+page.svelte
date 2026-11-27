<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import Icon from '$lib/components/Icon.svelte';
	import { toast } from '$lib/events';
	import { tree } from '$lib/tree.svelte';

	let state = $state<'loading' | 'empty'>('loading');

	onMount(async () => {
		await tree.refresh();
		const pages = tree.pages;
		if (!pages.length) {
			state = 'empty';
			return;
		}
		let last: string | null = null;
		try {
			last = localStorage.getItem('note-last-page');
		} catch {
			/* ignore */
		}
		const target = (last && tree.byId(last) ? last : tree.children(null)[0]?.id) ?? pages[0].id;
		await goto(`/p/${target}`, { replaceState: true });
	});

	async function newPage() {
		try {
			const created = await tree.create(null);
			await goto(`/p/${created.id}`);
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Could not create the page', 'error');
		}
	}

	const recent = $derived(
		[...tree.pages].sort((a, b) => b.updated_at - a.updated_at).slice(0, 5)
	);
</script>

<svelte:head><title>note</title></svelte:head>

{#if state === 'loading'}
	<div class="grid h-full place-items-center">
		<p class="font-mono text-xs uppercase tracking-wide text-muted">Opening notebook…</p>
	</div>
{:else}
	<div class="mx-auto flex w-full max-w-2xl flex-col items-start px-6 py-16 sm:py-24">
		<p class="font-hand text-2xl text-brand">a clean page</p>
		<h1 class="mt-2 font-display text-4xl font-bold tracking-tight sm:text-5xl">
			Nothing written yet.
		</h1>
		<p class="mt-3 max-w-md text-muted">
			Start with a page. Slash commands, headings and lists all work the way you'd expect.
		</p>
		<button
			type="button"
			class="mt-6 flex items-center gap-2 rounded-selector bg-brand px-5 py-2.5 font-medium text-primary-content transition hover:opacity-90"
			onclick={newPage}
			data-testid="empty-new-page"
		>
			<Icon name="plus" size={16} />
			New page
		</button>

		{#if recent.length}
			<div class="mt-14 w-full">
				<p class="font-mono text-[11px] uppercase tracking-wide text-muted">Recent</p>
				<div class="mt-2 divide-y divide-line rounded-box border border-line bg-card">
					{#each recent as page (page.id)}
						<a
							href="/p/{page.id}"
							class="flex items-center gap-3 px-4 py-3 text-sm hover:bg-base-200"
						>
							<span class="text-base">{page.icon ?? '📄'}</span>
							<span class="min-w-0 flex-1 truncate">{page.title || 'Untitled'}</span>
							<Icon name="chevronRight" size={13} class="text-muted" />
						</a>
					{/each}
				</div>
			</div>
		{/if}
	</div>
{/if}
