<script lang="ts">
	import { onMount } from 'svelte';
	import { beforeNavigate, goto } from '$app/navigation';
	import { api, ApiError } from '$lib/api';
	import { chrome } from '$lib/chrome.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import Editor from '$lib/editor/Editor.svelte';
	import MarkdownEditor, { type MarkdownEditorApi } from '$lib/markdown/MarkdownEditor.svelte';
	import { CALLOUT_EMOJIS } from '$lib/editor/extensions/callout';
	import { PageSaver, type Draft } from '$lib/editor/saver.svelte';
	import type { EditorApi } from '$lib/editor/types';
	import { pageMeta, toast } from '$lib/events';
	import { tree } from '$lib/tree.svelte';
	import type { PageData } from '$lib/types';
	import type { JSONContent } from '@tiptap/core';

	let { id }: { id: string } = $props();

	let loading = $state(true);
	let error = $state<string | null>(null);
	let page = $state.raw<PageData | null>(null);
	let saver = $state.raw<PageSaver | null>(null);
	let title = $state('');
	let icon = $state<string | null>(null);
	let draft = $state<Draft | null>(null);
	let iconPicker = $state(false);
	let editorApi = $state.raw<EditorApi | null>(null);
	let markdownApi = $state.raw<MarkdownEditorApi | null>(null);
	const isMarkdown = $derived(page?.content.type === 'markdown');
	let titleEl = $state<HTMLTextAreaElement | undefined>();
	let allowLeave = false;
	let leaving = false;

	$effect(() => {
		if (saver) chrome.setSaveState(saver.state);
	});

	$effect(() => {
		if (!editorApi) return;
		const meta = new Map(
			tree.pages.map((entry) => [entry.id, { title: entry.title, icon: entry.icon }])
		);
		editorApi.syncSubpages(meta);
	});

	onMount(() => {
		void load();
		trackLastPage();

		const unsubscribeMeta = pageMeta.on((event) => {
			if (event.id !== id) return;
			if (event.title !== undefined) {
				title = event.title;
				resizeTitle();
				saver?.updateTitle(event.title);
			}
			if (event.icon !== undefined) {
				icon = event.icon;
				saver?.updateIcon(event.icon);
			}
		});

		const onVisibility = () => {
			if (document.visibilityState === 'hidden') void saver?.flush();
		};
		const onPageHide = () => {
			void saver?.flush();
		};
		const onBeforeUnload = (event: BeforeUnloadEvent) => {
			if (saver?.pending) {
				event.preventDefault();
				event.returnValue = '';
			}
		};

		document.addEventListener('visibilitychange', onVisibility);
		window.addEventListener('pagehide', onPageHide);
		window.addEventListener('beforeunload', onBeforeUnload);

		beforeNavigate((navigation) => {
			if (allowLeave || !saver?.pending) return;
			if (navigation.to?.url.pathname === `/p/${id}`) return;
			navigation.cancel();
			if (leaving) return;
			leaving = true;
			void saver.flush().finally(() => {
				allowLeave = true;
				const target = navigation.to?.url;
				void goto(target ? target.pathname + target.search + target.hash : '/');
			});
		});

		return () => {
			unsubscribeMeta();
			document.removeEventListener('visibilitychange', onVisibility);
			window.removeEventListener('pagehide', onPageHide);
			window.removeEventListener('beforeunload', onBeforeUnload);
			void saver?.flush();
			saver?.dispose();
		};
	});

	async function load() {
		loading = true;
		error = null;
		try {
			const data = await api.getPage(id);
			// A deep link into another workspace switches the sidebar to it.
			if (data.workspace_id !== tree.workspaceId) void tree.selectWorkspace(data.workspace_id);
			page = data;
			title = data.title;
			icon = data.icon;
			saver = new PageSaver(data);
			draft = saver.draftAvailable;
			if (data.title === '' && titleEl) resizeTitle();
		} catch (err) {
			if (err instanceof ApiError && err.status === 404) {
				error = 'This page is in the trash, or it never existed.';
			} else {
				error = err instanceof Error ? err.message : 'Could not open this page.';
			}
		} finally {
			loading = false;
		}
	}

	function trackLastPage() {
		try {
			localStorage.setItem('note-last-page', id);
		} catch {
			/* ignore */
		}
	}

	function resizeTitle() {
		if (!titleEl) return;
		titleEl.style.height = 'auto';
		titleEl.style.height = `${titleEl.scrollHeight}px`;
	}

	function onTitleInput() {
		resizeTitle();
		saver?.updateTitle(title);
		tree.patchLocal(id, { title });
		pageMeta.emit({ id, title });
	}

	function onTitleKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') {
			event.preventDefault();
			if (isMarkdown) markdownApi?.focus();
			else editorApi?.focusStart();
		} else if (event.key === 'Escape') {
			titleEl?.blur();
		}
	}

	function focusTitle() {
		titleEl?.focus();
		const end = titleEl?.value.length ?? 0;
		titleEl?.setSelectionRange(end, end);
	}

	function setEmoji(emoji: string | null) {
		icon = emoji;
		iconPicker = false;
		saver?.updateIcon(emoji);
		tree.patchLocal(id, { icon });
		pageMeta.emit({ id, icon: emoji });
	}

	async function onCreateSubpage() {
		try {
			const created = await api.createPage({ parent_id: id });
			await tree.refresh();
			tree.expand(id);
			return { id: created.id, title: created.title, icon: created.icon };
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Could not create the sub-page', 'error');
			return null;
		}
	}

	async function reloadPage() {
		if (!saver) return;
		try {
			const latest = await api.getPage(id);
			saver.reload(latest);
			page = latest;
			title = latest.title;
			icon = latest.icon;
			setBody(latest.content as JSONContent);
			toast('Loaded the latest version');
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Could not reload', 'error');
		}
	}

	async function overwritePage() {
		await saver?.overwrite();
		toast('Saved your version over the other tab');
	}

	function restoreDraft() {
		if (!draft || !saver) return;
		const stored = draft;
		draft = null;
		title = stored.title;
		icon = stored.icon;
		resizeTitle();
		saver.applyDraft(stored);
		setBody(stored.content);
		tree.patchLocal(id, { title: stored.title, icon: stored.icon });
	}

	/** Pushes a body (server reload or restored draft) into whichever editor is open. */
	function setBody(content: JSONContent) {
		if (!page) return;
		// A body of the other kind can't go into the mounted editor: swap the
		// page content so the {#if} below remounts the matching editor with it.
		if ((content.type === 'markdown') !== isMarkdown) page = { ...page, content: content as PageData['content'] };
		else if (content.type === 'markdown') markdownApi?.setText(content.text ?? '');
		else editorApi?.setContent(content);
	}

	function discardDraft() {
		saver?.discardDraft();
		draft = null;
	}

	function formatDate(ms: number) {
		return new Date(ms).toLocaleDateString(undefined, {
			year: 'numeric',
			month: 'short',
			day: 'numeric'
		});
	}
</script>

<svelte:head><title>{title || 'Untitled'} · note</title></svelte:head>

{#if loading}
	<div class="mx-auto w-full max-w-[760px] px-6 pt-16 lg:pl-16">
		<div class="h-10 w-2/3 animate-pulse rounded-lg bg-base-200"></div>
		<div class="mt-8 space-y-3">
			<div class="h-4 w-full animate-pulse rounded bg-base-200"></div>
			<div class="h-4 w-5/6 animate-pulse rounded bg-base-200"></div>
			<div class="h-4 w-2/3 animate-pulse rounded bg-base-200"></div>
		</div>
	</div>
{:else if error}
	<div class="mx-auto flex max-w-md flex-col items-start px-6 py-24">
		<p class="text-sm font-semibold text-secondary">Something went wrong</p>
		<h1 class="mt-2 font-display text-3xl font-bold tracking-tight">{error}</h1>
		<button
			type="button"
			class="mt-6 flex items-center gap-2 rounded-selector bg-brand px-5 py-2.5 text-sm font-medium text-primary-content"
			onclick={() => goto('/')}
		>
			<Icon name="arrowLeft" size={15} />
			Back to the notebook
		</button>
	</div>
{:else if page && saver}
	{#if saver.conflictVersion !== null}
		<div class="mx-auto w-full max-w-[760px] px-4 pt-4 sm:px-6 lg:pl-16">
			<div class="flex flex-wrap items-center gap-2 rounded-2xl border border-rose/30 bg-rose-soft px-4 py-2.5 text-sm text-base-content">
				<Icon name="alert" size={15} class="text-rose" />
				<span class="min-w-0 flex-1">This page changed in another tab. Reload it, or keep what you typed and overwrite.</span>
				<button
					type="button"
					class="rounded-selector border border-line bg-card px-3 py-1 text-xs"
					onclick={reloadPage}
				>
					Reload
				</button>
				<button
					type="button"
					class="rounded-selector bg-brand px-3 py-1 text-xs text-primary-content"
					onclick={overwritePage}
				>
					Overwrite
				</button>
			</div>
		</div>
	{/if}

	{#if draft}
		<div class="mx-auto w-full max-w-[760px] px-4 pt-4 sm:px-6 lg:pl-16">
			<div class="flex flex-wrap items-center gap-2 rounded-2xl border border-line bg-brand-soft px-4 py-2.5 text-sm">
				<Icon name="clock" size={15} class="text-brand" />
				<span class="min-w-0 flex-1">You have an unsaved draft from {formatDate(draft.savedAt)} in this browser.</span>
				<button
					type="button"
					class="rounded-selector border border-line bg-card px-3 py-1 text-xs"
					onclick={discardDraft}
				>
					Discard
				</button>
				<button
					type="button"
					class="rounded-selector bg-brand px-3 py-1 text-xs text-primary-content"
					onclick={restoreDraft}
				>
					Restore draft
				</button>
			</div>
		</div>
	{/if}

	<div
		class="mx-auto w-full px-4 pt-8 sm:px-6 sm:pt-12 {isMarkdown ? 'max-w-[1240px]' : 'max-w-[760px] lg:pl-16'}"
	>
		<div class="group relative">
			{#if icon}
				<button
					type="button"
					class="focus-ring mb-2 block rounded-xl text-5xl leading-none transition hover:opacity-80 sm:text-6xl"
					aria-label="Change page icon"
					title="Change icon"
					onclick={() => (iconPicker = !iconPicker)}
					data-testid="page-icon"
				>
					{icon}
				</button>
			{:else}
				<button
					type="button"
					class="focus-ring mb-1 flex items-center gap-1.5 rounded-lg px-1 py-1 font-mono text-[11px] text-muted opacity-0 transition group-hover:opacity-100 hover:bg-base-200"
					onclick={() => (iconPicker = !iconPicker)}
				>
					<Icon name="sparkle" size={13} />
					Add icon
				</button>
			{/if}

			{#if iconPicker}
				<div class="hs-menu absolute left-0 top-full z-50 mt-1 w-[312px] p-2" role="dialog" aria-label="Pick an icon">
					<div class="grid grid-cols-8 gap-0.5">
						{#each CALLOUT_EMOJIS as emoji (emoji)}
							<button
								type="button"
								class="grid h-8 w-8 place-items-center rounded-lg text-lg hover:bg-base-200"
								onclick={() => setEmoji(emoji)}
							>
								{emoji}
							</button>
						{/each}
					</div>
					{#if icon}
						<button
							type="button"
							class="mt-1 flex w-full items-center gap-1.5 rounded-lg px-2 py-1.5 text-xs text-muted hover:bg-base-200"
							onclick={() => setEmoji(null)}
						>
							<Icon name="close" size={13} />
							Remove icon
						</button>
					{/if}
				</div>
			{/if}

			{#if iconPicker}
				<button
					type="button"
					class="fixed inset-0 z-40 cursor-default"
					aria-label="Close icon picker"
					tabindex="-1"
					onclick={() => (iconPicker = false)}
				></button>
			{/if}

			<textarea
				bind:this={titleEl}
				bind:value={title}
				rows="1"
				placeholder="Untitled"
				class="title-input"
				oninput={onTitleInput}
				onkeydown={onTitleKeydown}
				onblur={() => saver?.flush()}
				data-testid="page-title"
			></textarea>
			<p class="mt-2 font-mono text-[10px] uppercase tracking-wide text-muted">
				Edited {formatDate(page.updated_at)}
			</p>
		</div>
	</div>

	<!-- The /p/[id] route wraps PageView in {#key id}, so either editor is
	     mounted fresh for each page and never carries text across pages. -->
	{#if page.content.type === 'markdown'}
		<MarkdownEditor
			initialText={page.content.text ?? ''}
			{title}
			onChange={(text) => saver?.updateContent({ type: 'markdown', text })}
			onBlur={() => saver?.flush()}
			onSaveNow={() => saver?.flush()}
			onExitTitle={focusTitle}
			onReady={(api) => {
				markdownApi = api;
			}}
		/>
	{:else}
		<Editor
			pageId={id}
			initialContent={page.content as JSONContent}
			onChange={(content) => saver?.updateContent(content)}
			onFocus={() => {}}
			onBlur={() => saver?.flush()}
			onExitTitle={focusTitle}
			onNavigate={(pageId) => goto(`/p/${pageId}`)}
			onCreateSubpage={onCreateSubpage}
			onSearch={() => chrome.setSearchOpen(true)}
			onReady={(api) => {
				editorApi = api;
			}}
		/>
	{/if}
{/if}
