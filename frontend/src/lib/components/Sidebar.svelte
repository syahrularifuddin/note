<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { api } from '$lib/api';
	import { chrome } from '$lib/chrome.svelte';
	import { pageMeta, toast } from '$lib/events';
	import Icon from '$lib/components/Icon.svelte';
	import { session } from '$lib/session.svelte';
	import { tree } from '$lib/tree.svelte';
	import type { PageKind, PageSummary } from '$lib/types';

	let renamingId = $state<string | null>(null);
	let renameValue = $state('');
	let menu = $state<{ id: string; x: number; y: number; pickWorkspace?: boolean } | null>(null);
	let workspaceMenu = $state(false);
	let suppressClick = false;

	type DragState = {
		id: string;
		overId: string | null;
		zone: 'before' | 'after' | 'inside';
		rect: DOMRect | null;
		dragging: boolean;
	};
	let drag = $state<DragState | null>(null);

	const visible = $derived.by(() => {
		const out: { page: PageSummary; depth: number }[] = [];
		const walk = (parentId: string | null, depth: number) => {
			for (const child of tree.children(parentId)) {
				out.push({ page: child, depth });
				if (tree.isExpanded(child.id)) walk(child.id, depth + 1);
			}
		};
		walk(null, 0);
		return out;
	});

	const currentId = $derived(page.url.pathname.match(/^\/p\/([^/]+)/)?.[1] ?? null);

	$effect(() => {
		// Deep links should reveal the page in the tree, not hide it in a
		// collapsed folder.
		if (tree.loaded && currentId) tree.expandAncestors(currentId);
	});

	function navigate(id: string) {
		if (suppressClick || renamingId) return;
		chrome.setMobileSidebar(false);
		void goto(`/p/${id}`);
	}

	async function newPage(parentId: string | null, kind: PageKind = 'doc') {
		try {
			const created = await tree.create(parentId, '', kind);
			chrome.setMobileSidebar(false);
			await goto(`/p/${created.id}`);
			startRename(created);
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Could not create the page', 'error');
		}
	}

	let importInput = $state<HTMLInputElement | undefined>();

	/** "Import .md": each picked file becomes a new top-level markdown page. */
	async function importFiles(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const files = Array.from(input.files ?? []);
		input.value = '';
		let last: string | null = null;
		let imported = 0;
		for (const file of files) {
			if (file.size > 2 * 1024 * 1024) {
				toast(`${file.name} is over 2 MB`, 'error');
				continue;
			}
			try {
				let text = (await file.text()).replace(/\r\n?/g, '\n');
				let title = file.name.replace(/\.[^.]+$/, '');
				// A leading "# Title" becomes the page title instead of a duplicate heading.
				text = text.replace(/^\uFEFF/, '');
				const heading = text.match(/^#[ \t]+(.*?)[ \t]*(?:\n+|$)/);
				if (heading?.[1]) {
					title = heading[1];
					text = text.slice(heading[0].length);
				}
				const created = await tree.importMarkdown(null, title, text);
				last = created.id;
				imported++;
			} catch (err) {
				toast(err instanceof Error ? err.message : `Could not import ${file.name}`, 'error');
			}
		}
		if (last) {
			toast(imported > 1 ? `Imported ${imported} files` : 'Imported');
			chrome.setMobileSidebar(false);
			await goto(`/p/${last}`);
		}
	}

	function startRename(target: { id: string; title: string }) {
		renamingId = target.id;
		renameValue = target.title;
		menu = null;
		setTimeout(() => {
			const input = document.querySelector<HTMLInputElement>('[data-rename-input]');
			input?.focus();
			input?.select();
		});
	}

	async function commitRename() {
		if (!renamingId) return;
		const id = renamingId;
		const title = renameValue.trim();
		renamingId = null;
		if (tree.byId(id)?.title === title) return;
		try {
			await tree.rename(id, title);
			pageMeta.emit({ id, title });
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Could not rename the page', 'error');
		}
	}

	function openMenu(event: MouseEvent, id: string) {
		event.stopPropagation();
		const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
		menu = { id, x: Math.min(rect.left, window.innerWidth - 210), y: rect.bottom + 4 };
	}

	async function moveToWorkspace(workspaceId: string) {
		const target = menu ? tree.byId(menu.id) : undefined;
		menu = null;
		if (!target) return;
		const name = tree.workspaces.find((entry) => entry.id === workspaceId)?.name ?? 'workspace';
		// Read before the move: the refresh drops the subtree from this tree.
		const viewing = currentId !== null && isSelfOrDescendant(currentId, target.id);
		try {
			await tree.moveToWorkspace(target.id, workspaceId);
			toast(`Moved to ${name}`);
			// Follow an open page so the sidebar still shows it.
			if (viewing) await tree.selectWorkspace(workspaceId);
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Could not move the page', 'error');
		}
	}

	type MenuAction = 'rename' | 'child' | 'child-md' | 'duplicate' | 'workspace' | 'trash';

	async function menuAction(action: MenuAction) {
		if (action === 'workspace' && menu) {
			menu = { ...menu, pickWorkspace: true };
			return;
		}
		const target = menu ? tree.byId(menu.id) : undefined;
		menu = null;
		if (!target) return;
		try {
			if (action === 'rename') {
				startRename(target);
			} else if (action === 'child') {
				await newPage(target.id);
			} else if (action === 'child-md') {
				await newPage(target.id, 'markdown');
			} else if (action === 'duplicate') {
				const copy = await tree.duplicate(target.id);
				toast('Page duplicated');
				await goto(`/p/${copy.id}`);
			} else if (action === 'trash') {
				await tree.trash(target.id);
				toast('Moved to trash');
				if (currentId === target.id) await goto('/');
			}
		} catch (err) {
			toast(err instanceof Error ? err.message : 'That action failed', 'error');
		}
	}

	function isSelfOrDescendant(candidate: string, ancestor: string) {
		if (candidate === ancestor) return true;
		let walk = tree.byId(candidate);
		let guard = 0;
		while (walk?.parent_id && guard++ < 100) {
			if (walk.parent_id === ancestor) return true;
			walk = tree.byId(walk.parent_id);
		}
		return false;
	}

	function startDrag(event: PointerEvent, id: string) {
		if (event.button !== 0 || renamingId) return;
		const target = event.target as HTMLElement;
		if (target.closest('button') || target.closest('[data-rename-input]')) return;

		const startX = event.clientX;
		const startY = event.clientY;
		let active = false;

		const onMove = (moveEvent: PointerEvent) => {
			if (!active) {
				if (Math.hypot(moveEvent.clientX - startX, moveEvent.clientY - startY) < 6) return;
				active = true;
				document.body.style.userSelect = 'none';
				drag = { id, overId: null, zone: 'before', rect: null, dragging: true };
			}
			updateDropTarget(moveEvent.clientX, moveEvent.clientY, id);
		};

		const onUp = () => {
			window.removeEventListener('pointermove', onMove);
			window.removeEventListener('pointerup', onUp);
			document.body.style.userSelect = '';
			if (active) {
				suppressClick = true;
				const state = drag;
				drag = null;
				setTimeout(() => (suppressClick = false), 0);
				if (state?.overId) void dropPage(state);
			}
		};

		window.addEventListener('pointermove', onMove);
		window.addEventListener('pointerup', onUp);
	}

	function updateDropTarget(x: number, y: number, id: string) {
		const element = document.elementFromPoint(x, y)?.closest('[data-page-id]') as HTMLElement | null;
		if (!element || !drag) {
			drag = drag ? { ...drag, overId: null, rect: null } : null;
			return;
		}
		const overId = element.dataset.pageId!;
		if (overId === '__root__') {
			drag = { ...drag, overId, zone: 'inside', rect: null };
			return;
		}
		if (isSelfOrDescendant(overId, id)) {
			drag = { ...drag, overId: null, rect: null };
			return;
		}
		const rect = element.getBoundingClientRect();
		const relative = (y - rect.top) / rect.height;
		const zone = relative < 0.3 ? 'before' : relative > 0.7 ? 'after' : 'inside';
		drag = { ...drag, overId, zone, rect };
	}

	async function dropPage(state: DragState) {
		if (!state.overId) return;
		const target = tree.byId(state.overId);
		if (!target) {
			// Dropped on the "top level" strip.
			await tree.move(state.id, null, null).catch(() => toast('Could not move the page', 'error'));
			return;
		}
		let parentId: string | null;
		let afterId: string | null;
		if (state.zone === 'inside') {
			parentId = target.id;
			afterId = tree.children(target.id).at(-1)?.id ?? null;
			tree.expand(target.id);
		} else {
			parentId = target.parent_id;
			const siblings = tree.children(parentId);
			if (state.zone === 'before') {
				const index = siblings.findIndex((sibling) => sibling.id === target.id);
				afterId = index > 0 ? siblings[index - 1].id : null;
			} else {
				afterId = target.id;
			}
		}
		if (parentId === state.id) return;
		try {
			await tree.move(state.id, parentId, afterId);
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Could not move the page', 'error');
		}
	}

	async function switchWorkspace(id: string) {
		workspaceMenu = false;
		chrome.setMobileSidebar(false);
		await tree.selectWorkspace(id);
		await goto('/');
	}

	// ponytail: native prompt/confirm for workspace names; swap for an inline
	// form if this gets used often.
	async function workspaceAction(action: 'new' | 'rename' | 'delete') {
		workspaceMenu = false;
		const current = tree.workspace;
		try {
			if (action === 'new') {
				const name = prompt('Workspace name')?.trim();
				if (!name) return;
				await tree.createWorkspace(name);
				await goto('/');
			} else if (action === 'rename' && current) {
				const name = prompt('Rename workspace', current.name)?.trim();
				if (!name || name === current.name) return;
				await tree.renameWorkspace(current.id, name);
			} else if (action === 'delete' && current) {
				if (!confirm(`Delete the workspace "${current.name}"? It must be empty.`)) return;
				await tree.deleteWorkspace(current.id);
				toast('Workspace deleted');
				await goto('/');
			}
		} catch (err) {
			toast(err instanceof Error ? err.message : 'That action failed', 'error');
		}
	}

	async function logout() {
		await api.logout().catch(() => {});
		// A full reload, not goto: the next account to sign in must not start
		// from this one's in-memory page tree.
		location.assign('/login');
	}

	function onKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape') {
			menu = null;
			workspaceMenu = false;
			drag = null;
		}
	}
</script>

<svelte:window onkeydown={onKeydown} />

{#if chrome.mobileSidebar}
	<button
		type="button"
		class="fixed inset-0 z-40 bg-terminal/30 backdrop-blur-[2px] lg:hidden"
		aria-label="Close sidebar"
		onclick={() => chrome.setMobileSidebar(false)}
	></button>
{/if}

<aside
	class="fixed inset-y-0 left-0 z-40 flex w-[280px] shrink-0 flex-col border-r border-line bg-base-200 transition-transform duration-200 lg:static lg:z-auto lg:translate-x-0 {chrome.sidebarCollapsed
		? 'lg:hidden'
		: ''} {chrome.mobileSidebar ? 'translate-x-0' : '-translate-x-full'}"
	aria-label="Pages"
>
	<div class="flex items-center justify-between px-3 pt-3 pb-1">
		<button
			type="button"
			class="focus-ring flex min-w-0 items-center gap-2 rounded-xl px-1.5 py-1 hover:bg-base-300"
			aria-haspopup="menu"
			aria-expanded={workspaceMenu}
			title="Switch workspace"
			onclick={() => (workspaceMenu = !workspaceMenu)}
			data-testid="workspace-switcher"
		>
			<span
				class="grid h-7 w-7 shrink-0 place-items-center rounded-lg bg-brand font-display text-sm font-bold text-primary-content"
			>
				{(tree.workspace?.name ?? 'n').slice(0, 1).toUpperCase()}
			</span>
			<span class="truncate font-display text-base font-bold tracking-tight">
				{tree.workspace?.name ?? 'note'}
			</span>
			<Icon name="chevronDown" size={12} class="shrink-0 text-muted" />
		</button>
		<div class="flex items-center gap-0.5">
			<button
				type="button"
				class="focus-ring grid h-7 w-7 place-items-center rounded-lg text-muted hover:bg-base-300"
				aria-label="Search"
				title="Search (Cmd/Ctrl+K)"
				onclick={() => chrome.setSearchOpen(true)}
			>
				<Icon name="search" size={15} />
			</button>
			<button
				type="button"
				class="focus-ring grid h-7 w-7 place-items-center rounded-lg text-muted hover:bg-base-300"
				aria-label="New page"
				title="New page"
				onclick={() => newPage(null)}
				data-testid="new-page"
			>
				<Icon name="plus" size={16} />
			</button>
			<button
				type="button"
				class="focus-ring grid h-7 w-7 place-items-center rounded-lg text-muted hover:bg-base-300"
				aria-label="New markdown page"
				title="New markdown page"
				onclick={() => newPage(null, 'markdown')}
				data-testid="new-markdown-page"
			>
				<Icon name="markdown" size={16} />
			</button>
			<button
				type="button"
				class="focus-ring grid h-7 w-7 place-items-center rounded-lg text-muted hover:bg-base-300 lg:hidden"
				aria-label="Close sidebar"
				onclick={() => chrome.setMobileSidebar(false)}
			>
				<Icon name="close" size={15} />
			</button>
		</div>
	</div>

	<div class="mt-1 flex-1 overflow-y-auto overflow-x-hidden px-2 pb-4">
		{#if tree.loading && !tree.loaded}
			<p class="px-2 py-3 font-mono text-[11px] uppercase tracking-wide text-muted">Loading…</p>
		{:else if !visible.length}
			<p class="px-2 py-3 text-sm text-muted">No pages yet.</p>
		{/if}

		{#each visible as row (row.page.id)}
			<div
				data-page-id={row.page.id}
				class="group relative flex h-8 items-center rounded-lg pr-1 {drag?.overId === row.page.id &&
				drag.zone === 'inside'
					? 'bg-brand-soft'
					: ''} {currentId === row.page.id ? 'bg-base-300/70' : 'hover:bg-base-300/50'}"
				style:padding-left={`${row.depth * 14}px`}
				onpointerdown={(event) => startDrag(event, row.page.id)}
				onclick={() => navigate(row.page.id)}
				onkeydown={(event) => {
					if (event.key === 'Enter') navigate(row.page.id);
				}}
				role="treeitem"
				aria-selected={currentId === row.page.id}
				aria-expanded={tree.hasChildren(row.page.id) ? tree.isExpanded(row.page.id) : undefined}
				tabindex="0"
			>
				{#if tree.hasChildren(row.page.id)}
					<button
						type="button"
						class="focus-ring grid h-5 w-5 shrink-0 place-items-center rounded text-muted hover:bg-base-300"
						aria-label={tree.isExpanded(row.page.id) ? 'Collapse' : 'Expand'}
						onclick={(event) => {
							event.stopPropagation();
							tree.toggle(row.page.id);
						}}
					>
						<Icon name={tree.isExpanded(row.page.id) ? 'chevronDown' : 'chevronRight'} size={12} />
					</button>
				{:else}
					<span class="w-5 shrink-0"></span>
				{/if}

				{#if renamingId === row.page.id}
					<input
						data-rename-input
						bind:value={renameValue}
						class="min-w-0 flex-1 rounded border border-brand bg-card px-1 py-0.5 text-sm outline-none"
						onkeydown={(event) => {
							if (event.key === 'Enter') {
								event.preventDefault();
								void commitRename();
							} else if (event.key === 'Escape') {
								event.preventDefault();
								renamingId = null;
							}
						}}
						onblur={() => void commitRename()}
						onclick={(event) => event.stopPropagation()}
						onpointerdown={(event) => event.stopPropagation()}
					/>
				{:else}
					<span class="mr-1.5 shrink-0 text-[13px] leading-none" aria-hidden="true">
						{#if row.page.icon}
							{row.page.icon}
						{:else if row.page.kind === 'markdown'}
							<Icon name="markdown" size={14} class="text-muted" />
						{/if}
					</span>
					<span class="min-w-0 flex-1 truncate text-[13.5px] {row.page.title ? '' : 'text-muted'}">
						{row.page.title || 'Untitled'}
					</span>
				{/if}

				<div class="ml-1 hidden shrink-0 items-center gap-0.5 group-hover:flex">
					<button
						type="button"
						class="focus-ring grid h-6 w-6 place-items-center rounded text-muted hover:bg-base-100"
						aria-label="Add a page inside"
						title="Add a page inside"
						onclick={(event) => {
							event.stopPropagation();
							void newPage(row.page.id);
						}}
					>
						<Icon name="plus" size={13} />
					</button>
					<button
						type="button"
						class="focus-ring grid h-6 w-6 place-items-center rounded text-muted hover:bg-base-100"
						aria-label="Page options"
						onclick={(event) => openMenu(event, row.page.id)}
					>
						<Icon name="more" size={14} />
					</button>
				</div>
			</div>
		{/each}

		<div
			data-page-id="__root__"
			class="mt-1 h-10 rounded-lg border border-dashed border-line/70 {drag?.overId === '__root__'
				? 'bg-brand-soft'
				: 'opacity-0'}"
			aria-hidden="true"
		></div>
	</div>

	<div class="flex items-center gap-1 border-t border-line px-2 py-2">
		<button
			type="button"
			class="focus-ring flex flex-1 items-center gap-2 rounded-lg px-2 py-1.5 text-sm text-muted hover:bg-base-300"
			onclick={() => chrome.setTrashOpen(true)}
		>
			<Icon name="trash" size={14} />
			Trash
		</button>
		<button
			type="button"
			class="focus-ring grid h-8 w-8 place-items-center rounded-lg text-muted hover:bg-base-300"
			aria-label="Import markdown files"
			title="Import .md files"
			onclick={() => importInput?.click()}
		>
			<Icon name="upload" size={15} />
		</button>
		<a
			href="/share"
			class="focus-ring grid h-8 w-8 place-items-center rounded-lg text-muted hover:bg-base-300"
			aria-label="Share a secret"
			title="Share a one-time secret"
			onclick={() => chrome.setMobileSidebar(false)}
		>
			<Icon name="link" size={15} />
		</a>
		<a
			href="/guide/markdown"
			class="focus-ring grid h-8 w-8 place-items-center rounded-lg text-muted hover:bg-base-300"
			aria-label="Markdown guide"
			title="Markdown guide"
			onclick={() => chrome.setMobileSidebar(false)}
		>
			<Icon name="help" size={15} />
		</a>
		<input
			bind:this={importInput}
			type="file"
			accept=".md,.markdown,.mdown,.mkd,.txt,text/markdown,text/plain"
			multiple
			class="hidden"
			onchange={importFiles}
		/>
		<button
			type="button"
			class="focus-ring grid h-8 w-8 place-items-center rounded-lg text-muted hover:bg-base-300"
			aria-label="Log out"
			title="Log out"
			onclick={logout}
		>
			<Icon name="logout" size={15} />
		</button>
	</div>
</aside>

{#if drag?.rect && drag.overId && drag.zone !== 'inside'}
	<div
		class="pointer-events-none fixed z-50 h-[2px] rounded-full bg-brand"
		style:left="{drag.rect.left}px"
		style:width="{drag.rect.width}px"
		style:top="{drag.zone === 'before' ? drag.rect.top : drag.rect.bottom}px"
	></div>
{/if}

{#if workspaceMenu}
	<button
		type="button"
		class="fixed inset-0 z-40 cursor-default"
		aria-label="Close menu"
		tabindex="-1"
		onclick={() => (workspaceMenu = false)}
	></button>
	<div class="hs-menu fixed top-12 left-3 z-50 w-[240px]" role="menu">
		<p class="px-2.5 pt-1 pb-1.5 font-mono text-[11px] uppercase tracking-wide text-muted">
			Workspaces
		</p>
		{#each tree.workspaces as workspace (workspace.id)}
			<button
				type="button"
				role="menuitemradio"
				aria-checked={workspace.id === tree.workspaceId}
				class="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-sm hover:bg-base-200"
				onclick={() => switchWorkspace(workspace.id)}
			>
				<span class="min-w-0 flex-1 truncate">{workspace.name}</span>
				{#if workspace.id === tree.workspaceId}
					<Icon name="check" size={14} class="text-brand" />
				{/if}
			</button>
		{/each}
		<div class="my-1 border-t border-line"></div>
		{#each [{ key: 'new', label: 'New workspace', icon: 'plus' }, { key: 'rename', label: 'Rename workspace', icon: 'type' }, { key: 'delete', label: 'Delete workspace', icon: 'trash' }] as option (option.key)}
			<button
				type="button"
				role="menuitem"
				class="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-sm hover:bg-base-200 {option.key ===
				'delete'
					? 'text-rose'
					: ''}"
				onclick={() => workspaceAction(option.key as 'new' | 'rename' | 'delete')}
			>
				<Icon name={option.icon as 'type'} size={14} />
				{option.label}
			</button>
		{/each}
	</div>
{/if}

{#if menu}
	<button
		type="button"
		class="fixed inset-0 z-40 cursor-default"
		aria-label="Close menu"
		tabindex="-1"
		onclick={() => (menu = null)}
	></button>
	<div
		class="hs-menu fixed z-50 w-[200px]"
		style:left="{menu.x}px"
		style:top="{menu.y}px"
		role="menu"
	>
		{#if menu.pickWorkspace}
			<p class="px-2.5 pt-1 pb-1.5 font-mono text-[11px] uppercase tracking-wide text-muted">
				Move to
			</p>
			{#each tree.workspaces.filter((entry) => entry.id !== tree.workspaceId) as workspace (workspace.id)}
				<button
					type="button"
					role="menuitem"
					class="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-sm hover:bg-base-200"
					onclick={() => moveToWorkspace(workspace.id)}
				>
					<span class="min-w-0 flex-1 truncate">{workspace.name}</span>
				</button>
			{/each}
		{:else}
		{#each [{ key: 'rename', label: 'Rename', icon: 'type' }, { key: 'child', label: 'Add page inside', icon: 'plus' }, { key: 'child-md', label: 'Add markdown inside', icon: 'markdown' }, { key: 'duplicate', label: 'Duplicate', icon: 'copy' }, ...(tree.workspaces.length > 1 ? [{ key: 'workspace', label: 'Move to workspace', icon: 'chevronRight' }] : []), { key: 'trash', label: 'Move to trash', icon: 'trash' }] as option (option.key)}
			<button
				type="button"
				role="menuitem"
				class="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-sm hover:bg-base-200 {option.key ===
				'trash'
					? 'text-rose'
					: ''}"
				onclick={() => menuAction(option.key as MenuAction)}
			>
				<Icon name={option.icon as 'type'} size={14} />
				{option.label}
			</button>
		{/each}
		{/if}
	</div>
{/if}
