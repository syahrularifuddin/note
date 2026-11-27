<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { chrome } from '$lib/chrome.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import { tree } from '$lib/tree.svelte';
	import { toast } from '$lib/events';
	import { theme } from '$lib/theme.svelte';

	let themeMenu = $state(false);

	const currentId = $derived(page.url.pathname.match(/^\/p\/([^/]+)/)?.[1] ?? null);
	const current = $derived(currentId ? tree.byId(currentId) : undefined);
	const ancestors = $derived(currentId ? tree.ancestors(currentId) : []);

	const saveLabel: Record<string, string> = {
		saved: 'Saved',
		saving: 'Saving…',
		dirty: 'Unsaved',
		offline: 'Offline, retrying',
		conflict: 'Changed elsewhere'
	};
	const saveTone = $derived(
		chrome.saveState === 'offline' || chrome.saveState === 'conflict'
			? 'text-rose'
			: chrome.saveState === 'dirty'
				? 'text-muted'
				: 'text-muted'
	);

	function chooseTheme(choice: 'system' | 'light' | 'dark') {
		theme.applyChoice(choice);
		themeMenu = false;
	}

	const themeIcon = $derived(
		theme.choice === 'system' ? 'monitor' : theme.dark ? 'moon' : 'sun'
	);
</script>

<header class="relative z-30 flex h-14 shrink-0 items-center gap-2 border-b border-line bg-base-100/90 px-3 backdrop-blur lg:px-6">
	<button
		type="button"
		class="focus-ring grid h-8 w-8 place-items-center rounded-lg text-muted hover:bg-base-200 lg:hidden"
		aria-label="Open sidebar"
		onclick={() => chrome.setMobileSidebar(true)}
	>
		<Icon name="panelLeft" />
	</button>
	<button
		type="button"
		class="focus-ring hidden h-8 w-8 place-items-center rounded-lg text-muted hover:bg-base-200 lg:grid"
		aria-label="Toggle sidebar"
		onclick={() => chrome.toggleSidebar()}
	>
		<Icon name="panelLeft" />
	</button>

	<nav class="flex min-w-0 flex-1 items-center gap-1 text-sm" aria-label="Breadcrumb">
		<button
			type="button"
			class="focus-ring shrink-0 rounded px-1.5 py-1 text-muted hover:bg-base-200"
			onclick={() => goto('/')}
			title="Home"
		>
			<Icon name="page" size={15} />
		</button>
		{#each ancestors as ancestor (ancestor.id)}
			<Icon name="chevronRight" size={12} class="shrink-0 text-muted/60" />
			<button
				type="button"
				class="focus-ring max-w-[150px] shrink-0 truncate rounded px-1.5 py-1 text-muted hover:bg-base-200"
				onclick={() => goto(`/p/${ancestor.id}`)}
			>
				{ancestor.title || 'Untitled'}
			</button>
		{/each}
		{#if current}
			<Icon name="chevronRight" size={12} class="shrink-0 text-muted/60" />
			<span class="flex min-w-0 items-center gap-1.5 truncate px-1 font-medium">
				{#if current.icon}<span aria-hidden="true">{current.icon}</span>{/if}
				<span class="truncate">{current.title || 'Untitled'}</span>
			</span>
		{/if}
	</nav>

	<div class="flex shrink-0 items-center gap-1">
		<span
			class="hidden items-center gap-1.5 rounded-selector px-2 py-1 font-mono text-[11px] sm:flex {saveTone}"
			title={saveLabel[chrome.saveState]}
			data-testid="save-state"
		>
			<span
				class="inline-block h-1.5 w-1.5 rounded-full {chrome.saveState === 'saved'
					? 'bg-brand'
					: chrome.saveState === 'offline' || chrome.saveState === 'conflict'
						? 'bg-rose'
						: 'bg-muted'}"
			></span>
			{saveLabel[chrome.saveState]}
		</span>

		<button
			type="button"
			class="focus-ring grid h-8 w-8 place-items-center rounded-lg text-muted hover:bg-base-200"
			aria-label="New page"
			title="New page"
			onclick={async () => {
				try {
					const created = await tree.create(null);
					await goto(`/p/${created.id}`);
				} catch (err) {
					toast(err instanceof Error ? err.message : 'Could not create the page', 'error');
				}
			}}
			data-testid="new-page-top"
		>
			<Icon name="plus" size={16} />
		</button>

		<button
			type="button"
			class="focus-ring flex h-8 items-center gap-1.5 rounded-selector px-2 text-muted hover:bg-base-200"
			onclick={() => chrome.setSearchOpen(true)}
			aria-label="Search pages"
			title="Search (Cmd/Ctrl+K)"
		>
			<Icon name="search" size={15} />
			<span class="hidden font-mono text-[11px] md:inline">⌘K</span>
		</button>

		<div class="relative">
			<button
				type="button"
				class="focus-ring grid h-8 w-8 place-items-center rounded-lg text-muted hover:bg-base-200"
				aria-label="Theme"
				aria-haspopup="menu"
				aria-expanded={themeMenu}
				onclick={() => (themeMenu = !themeMenu)}
			>
				<Icon name={themeIcon} size={16} />
			</button>
			{#if themeMenu}
				<div class="hs-menu absolute right-0 top-10 z-50 w-40" role="menu">
					{#each [{ key: 'system', label: 'System', icon: 'monitor' }, { key: 'light', label: 'Light', icon: 'sun' }, { key: 'dark', label: 'Dark', icon: 'moon' }] as option (option.key)}
						<button
							type="button"
							role="menuitemradio"
							aria-checked={theme.choice === option.key}
							class="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-sm hover:bg-base-200"
							onclick={() => chooseTheme(option.key as 'system' | 'light' | 'dark')}
						>
							<Icon name={option.icon as 'monitor'} size={14} class="text-muted" />
							<span class="flex-1">{option.label}</span>
							{#if theme.choice === option.key}
								<Icon name="check" size={14} class="text-brand" />
							{/if}
						</button>
					{/each}
				</div>
			{/if}
		</div>
	</div>
</header>

{#if themeMenu}
	<button
		type="button"
		class="fixed inset-0 z-20 cursor-default"
		aria-label="Close theme menu"
		tabindex="-1"
		onclick={() => (themeMenu = false)}
	></button>
{/if}
