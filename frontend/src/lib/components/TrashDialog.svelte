<script lang="ts">
	import { goto } from '$app/navigation';
	import { api } from '$lib/api';
	import { chrome } from '$lib/chrome.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { toast } from '$lib/events';
	import { tree } from '$lib/tree.svelte';
	import type { TrashItem } from '$lib/types';

	let items = $state<TrashItem[]>([]);
	let loading = $state(false);
	let confirmId = $state<string | null>(null);
	let busyId = $state<string | null>(null);

	$effect(() => {
		if (!chrome.trashOpen) return;
		confirmId = null;
		void load();
	});

	async function load() {
		loading = true;
		try {
			items = await api.listTrash(tree.workspaceId);
		} catch {
			toast('Could not load the trash', 'error');
		} finally {
			loading = false;
		}
	}

	async function restore(item: TrashItem) {
		busyId = item.id;
		try {
			const page = await tree.restore(item.id);
			toast('Page restored');
			items = items.filter((entry) => entry.id !== item.id);
			// If it went back under a deleted parent, it landed at the top level;
			// either way, opening it is what the user wants next.
			chrome.setTrashOpen(false);
			await goto(`/p/${page.id}`);
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Could not restore the page', 'error');
		} finally {
			busyId = null;
		}
	}

	async function remove(item: TrashItem) {
		if (confirmId !== item.id) {
			confirmId = item.id;
			return;
		}
		busyId = item.id;
		try {
			await tree.deleteForever(item.id);
			items = items.filter((entry) => entry.id !== item.id);
			toast('Deleted forever');
			confirmId = null;
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Could not delete the page', 'error');
		} finally {
			busyId = null;
		}
	}

	function close() {
		chrome.setTrashOpen(false);
	}
</script>

{#if chrome.trashOpen}
	<div class="fixed inset-0 z-[60] flex items-center justify-center p-3">
		<button
			type="button"
			class="absolute inset-0 bg-terminal/30 backdrop-blur-[2px]"
			aria-label="Close trash"
			onclick={close}
		></button>
		<div
			class="hs-menu relative flex max-h-[80vh] w-full max-w-[560px] flex-col overflow-hidden p-0"
			role="dialog"
			aria-modal="true"
			aria-label="Trash"
		>
			<div class="flex items-center justify-between border-b border-line px-4 py-3">
				<div>
					<h2 class="font-display text-lg font-bold tracking-tight">Trash</h2>
					<p class="text-xs text-muted">Restoring a page brings its subtree back.</p>
				</div>
				<button
					type="button"
					class="focus-ring grid h-8 w-8 place-items-center rounded-lg text-muted hover:bg-base-200"
					aria-label="Close"
					onclick={close}
				>
					<Icon name="close" size={15} />
				</button>
			</div>

			<div class="min-h-[80px] flex-1 overflow-y-auto p-2">
				{#if loading}
					<p class="px-3 py-6 text-center text-sm text-muted">Loading…</p>
				{:else if !items.length}
					<p class="px-3 py-8 text-center font-hand text-lg text-muted">Trash is empty.</p>
				{/if}
				{#each items as item (item.id)}
					<div class="flex items-center gap-2 rounded-xl px-2 py-2 hover:bg-base-200">
						<span class="grid h-8 w-8 shrink-0 place-items-center rounded-lg bg-base-200 text-sm">
							{item.icon ?? '📄'}
						</span>
						<div class="min-w-0 flex-1">
							<p class="truncate text-sm {item.title ? '' : 'text-muted'}">{item.title || 'Untitled'}</p>
							<p class="font-mono text-[10px] text-muted">
								deleted {new Date(item.deleted_at).toLocaleDateString()}
							</p>
						</div>
						<button
							type="button"
							class="focus-ring flex items-center gap-1 rounded-selector px-2.5 py-1 text-xs text-brand hover:bg-brand-soft disabled:opacity-50"
							disabled={busyId === item.id}
							onclick={() => restore(item)}
						>
							<Icon name="restore" size={13} />
							Restore
						</button>
						<button
							type="button"
							class="focus-ring flex items-center gap-1 rounded-selector px-2.5 py-1 text-xs text-rose hover:bg-rose-soft disabled:opacity-50"
							disabled={busyId === item.id}
							onclick={() => remove(item)}
						>
							<Icon name="trash" size={13} />
							{confirmId === item.id ? 'Confirm?' : 'Delete forever'}
						</button>
					</div>
				{/each}
			</div>
		</div>
	</div>
{/if}
