<script lang="ts" module>
	export type MarkdownView = 'write' | 'split' | 'preview';

	export type MarkdownEditorApi = {
		setText: (text: string) => void;
		focus: () => void;
	};
</script>

<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { api } from '$lib/api';
	import Icon from '$lib/components/Icon.svelte';
	import { toast } from '$lib/events';
	import type { IconName } from '$lib/icons';
	import { extractHeadings, renderMarkdown, stats, toHtmlDocument } from './render';
	import {
		continueList,
		indentLines,
		insertLink,
		prefixLines,
		wrapSelection,
		type Edit
	} from './text-ops';

	let {
		initialText,
		title,
		onChange,
		onBlur,
		onSaveNow,
		onExitTitle,
		onReady
	}: {
		initialText: string;
		title: string;
		onChange: (text: string) => void;
		onBlur: () => void;
		onSaveNow: () => void;
		onExitTitle: () => void;
		onReady: (api: MarkdownEditorApi) => void;
	} = $props();

	// The app is a client-only SPA (ssr = false in routes/+layout.ts), so
	// reading localStorage and navigator during init cannot cause a hydration mismatch.
	const VIEW_KEY = 'note-md-view';
	const isMac = typeof navigator !== 'undefined' && /mac|iphone|ipad/i.test(navigator.userAgent);
	const mod = isMac ? '⌘' : 'Ctrl+';

	// svelte-ignore state_referenced_locally
	let text = $state(initialText);
	let view = $state<MarkdownView>(readView());
	let outline = $state(false);
	let dragOver = $state(false);
	let exportOpen = $state(false);
	let textarea = $state<HTMLTextAreaElement | undefined>();
	let preview = $state<HTMLDivElement | undefined>();
	let fileInput = $state<HTMLInputElement | undefined>();
	let imageInput = $state<HTMLInputElement | undefined>();
	let syncing: 'editor' | 'preview' | null = null;

	// Rendering is cheap for notes, but a long document re-parsed on every key
	// still janks typing: render at most once per frame.
	// The first paint renders synchronously so the preview is never blank.
	// svelte-ignore state_referenced_locally
	let rendered = $state(renderMarkdown(initialText));
	$effect(() => {
		const source = text;
		if (view === 'write') return;
		const frame = requestAnimationFrame(() => {
			rendered = renderMarkdown(source);
		});
		// A newer edit or unmount cancels the pending render.
		return () => cancelAnimationFrame(frame);
	});

	const headings = $derived(outline ? extractHeadings(text) : []);
	const counts = $derived(stats(text));

	function readView(): MarkdownView {
		try {
			const stored = localStorage.getItem(VIEW_KEY);
			if (stored === 'write' || stored === 'split' || stored === 'preview') return stored;
		} catch {
			/* private mode */
		}
		return typeof window !== 'undefined' && window.innerWidth < 900 ? 'write' : 'split';
	}

	function setView(next: MarkdownView) {
		view = next;
		try {
			localStorage.setItem(VIEW_KEY, next);
		} catch {
			/* private mode */
		}
		if (next !== 'preview') requestAnimationFrame(() => textarea?.focus());
	}

	function togglePreview() {
		setView(view === 'write' ? 'split' : view === 'split' ? 'preview' : 'write');
	}

	onMount(() => {
		onReady({
			setText(next) {
				text = next;
			},
			async focus() {
				if (view === 'preview') {
					setView('split');
					await tick(); // the write pane is display:none until the DOM updates
				}
				textarea?.focus();
				textarea?.setSelectionRange(0, 0);
			}
		});
	});

	function commit(next: string) {
		// execCommand already fired `input`, so apply()'s own commit is a no-op.
		if (next === text) return;
		text = next;
		onChange(next);
	}

	/**
	 * Applies an edit through execCommand when the browser supports it, so the
	 * change lands on the native undo stack; falls back to a direct write.
	 */
	function apply(edit: Edit | null) {
		if (!edit || !textarea) return;
		textarea.focus();
		textarea.setSelectionRange(edit.from, edit.to);
		const before = textarea.value;
		// execCommand fires `input` synchronously, so compare with the value
		// captured before it, not with `text` (onInput has already updated it).
		// It can report failure after inserting, so only patch when the value is
		// unchanged, and patch from `before` so the edit never lands twice.
		document.execCommand?.('insertText', false, edit.insert);
		if (textarea.value === before && edit.insert !== before.slice(edit.from, edit.to)) {
			textarea.value = before.slice(0, edit.from) + edit.insert + before.slice(edit.to);
		}
		textarea.setSelectionRange(edit.selectFrom, edit.selectTo);
		commit(textarea.value);
	}

	function current() {
		return {
			value: textarea?.value ?? text,
			from: textarea?.selectionStart ?? 0,
			to: textarea?.selectionEnd ?? 0
		};
	}

	type Action = {
		key: string;
		icon: IconName;
		label: string;
		shortcut?: string;
		run: () => void;
	};

	const actions: Action[][] = [
		[
			{ key: 'h', icon: 'heading', label: 'Heading', run: () => apply(prefixLines(current(), '## ')) },
			{ key: 'b', icon: 'bold', label: 'Bold', shortcut: `${mod}B`, run: () => apply(wrapSelection(current(), '**', '**', 'bold text')) },
			{ key: 'i', icon: 'italic', label: 'Italic', shortcut: `${mod}I`, run: () => apply(wrapSelection(current(), '_', '_', 'italic text')) },
			{ key: 's', icon: 'strike', label: 'Strikethrough', shortcut: `${mod}⇧X`, run: () => apply(wrapSelection(current(), '~~', '~~', 'struck text')) }
		],
		[
			{ key: 'ul', icon: 'list', label: 'Bulleted list', run: () => apply(prefixLines(current(), '- ')) },
			{ key: 'ol', icon: 'listOrdered', label: 'Numbered list', run: () => apply(prefixLines(current(), '1. ')) },
			{ key: 'todo', icon: 'check', label: 'Task list', run: () => apply(prefixLines(current(), '- [ ] ')) },
			{ key: 'q', icon: 'quote', label: 'Quote', run: () => apply(prefixLines(current(), '> ')) }
		],
		[
			{ key: 'c', icon: 'code', label: 'Inline code', shortcut: `${mod}E`, run: () => apply(wrapSelection(current(), '`', '`', 'code')) },
			{ key: 'cb', icon: 'codeBlock', label: 'Code block', run: () => apply(wrapSelection(current(), '\n```\n', '\n```\n', 'code', true)) },
			{ key: 'l', icon: 'link', label: 'Link', shortcut: `${mod}K`, run: () => apply(insertLink(current())) },
			{ key: 'img', icon: 'image', label: 'Upload image', run: () => imageInput?.click() },
			{ key: 't', icon: 'table', label: 'Table', run: insertTable },
			{ key: 'hr', icon: 'divider', label: 'Divider', run: () => apply(insertBlock('---')) }
		]
	];

	function insertBlock(block: string): Edit {
		const { value, from, to } = current();
		const before = value.slice(0, from);
		const lead = before === '' || before.endsWith('\n\n') ? '' : before.endsWith('\n') ? '\n' : '\n\n';
		const insert = `${lead}${block}\n\n`;
		const end = from + insert.length;
		return { from, to, insert, selectFrom: end, selectTo: end };
	}

	function insertTable() {
		const edit = insertBlock('| Column | Column |\n| :----- | :----- |\n| Cell   | Cell   |');
		const start = edit.from + edit.insert.indexOf('Column');
		apply({ ...edit, selectFrom: start, selectTo: start + 'Column'.length });
	}

	// Esc then Tab moves focus out instead of indenting, so keyboard users
	// are never trapped in the textarea.
	let tabLeaves = false;

	function onKeydown(event: KeyboardEvent) {
		const leave = tabLeaves;
		tabLeaves = event.key === 'Escape';
		const meta = event.metaKey || event.ctrlKey;
		const key = event.key.toLowerCase();
		if (meta && !event.altKey) {
			const map: Record<string, () => void> = {
				b: () => apply(wrapSelection(current(), '**', '**', 'bold text')),
				i: () => apply(wrapSelection(current(), '_', '_', 'italic text')),
				e: () => apply(wrapSelection(current(), '`', '`', 'code')),
				k: () => apply(insertLink(current())),
				s: onSaveNow
			};
			if (event.shiftKey && key === 'x') {
				event.preventDefault();
				apply(wrapSelection(current(), '~~', '~~', 'struck text'));
				return;
			}
			if (event.shiftKey && key === 'p') {
				event.preventDefault();
				togglePreview();
				return;
			}
			if (!event.shiftKey && map[key]) {
				// Mod+K is the global search shortcut everywhere else; inside the
				// markdown textarea it inserts a link, like other editors.
				event.preventDefault();
				event.stopPropagation();
				map[key]();
				return;
			}
		}
		if (event.key === 'Tab' && !meta && !event.altKey && !leave) {
			event.preventDefault();
			apply(indentLines(current(), event.shiftKey));
			return;
		}
		if (event.key === 'Enter' && !meta && !event.shiftKey && !event.isComposing) {
			const edit = continueList(current());
			if (edit) {
				event.preventDefault();
				apply(edit);
			}
			return;
		}
		if (event.key === 'ArrowUp' && textarea?.selectionStart === 0 && textarea.selectionEnd === 0) {
			event.preventDefault();
			onExitTitle();
		}
	}

	function onInput() {
		commit(textarea?.value ?? '');
	}

	// Proportional scroll sync. Exact line mapping needs source positions the
	// renderer does not emit; proportional is close enough for prose.
	function syncFrom(source: 'editor' | 'preview') {
		if (view !== 'split' || !textarea || !preview) return;
		if (syncing && syncing !== source) return;
		syncing = source;
		const [from, to] = source === 'editor' ? [textarea, preview] : [preview, textarea];
		const ratio = from.scrollTop / Math.max(1, from.scrollHeight - from.clientHeight);
		to.scrollTop = ratio * (to.scrollHeight - to.clientHeight);
		requestAnimationFrame(() => (syncing = null));
	}

	async function uploadImages(files: File[]) {
		for (const file of files) {
			try {
				const result = await api.upload(file);
				const alt = file.name.replace(/\.[^.]+$/, '').replace(/[[\]]/g, '');
				apply(insertBlock(`![${alt}](<${result.url}>)`));
			} catch (err) {
				toast(err instanceof Error ? err.message : 'Upload failed', 'error');
			}
		}
	}

	const MD_TYPES = /\.(md|markdown|mdown|mkd|txt)$/i;
	const MAX_IMPORT = 2 * 1024 * 1024;

	async function importFile(file: File, mode: 'replace' | 'append') {
		// By extension only: a text/* type would let .html and friends through.
		if (!MD_TYPES.test(file.name)) {
			toast('Pick a .md or .txt file', 'error');
			return;
		}
		if (file.size > MAX_IMPORT) {
			toast('That file is over 2 MB', 'error');
			return;
		}
		const incoming = (await file.text()).replace(/\r\n?/g, '\n');
		if (mode === 'replace') {
			if (text.trim() && !confirm(`Replace this page's text with ${file.name}?`)) return;
			if (textarea) {
				textarea.focus();
				textarea.select();
				apply({ from: 0, to: text.length, insert: incoming, selectFrom: 0, selectTo: 0 });
			} else {
				commit(incoming);
			}
		} else {
			if (textarea) {
				textarea.setSelectionRange(text.length, text.length);
				apply(insertBlock(incoming.trim()));
			} else {
				commit(`${text.trimEnd()}\n\n${incoming}`);
			}
		}
		toast(`Imported ${file.name}`);
	}

	function onFilePicked(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = '';
		if (file) void importFile(file, 'replace');
	}

	function onImagePicked(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const files = Array.from(input.files ?? []);
		input.value = '';
		void uploadImages(files);
	}

	function onDrop(event: DragEvent) {
		dragOver = false;
		const files = Array.from(event.dataTransfer?.files ?? []);
		if (!files.length) return;
		event.preventDefault();
		const images = files.filter((file) => file.type.startsWith('image/'));
		const docs = files.filter((file) => !file.type.startsWith('image/'));
		if (images.length) void uploadImages(images);
		for (const file of docs) void importFile(file, 'append');
	}

	function onPaste(event: ClipboardEvent) {
		const images = Array.from(event.clipboardData?.files ?? []).filter((file) =>
			file.type.startsWith('image/')
		);
		if (!images.length) return;
		// Text copied alongside an image (Word, Docs) pastes normally; only a
		// bare image is taken over and uploaded.
		if (event.clipboardData?.getData('text/plain').trim()) return;
		event.preventDefault();
		void uploadImages(images);
	}

	function fileName(ext: string) {
		const base = (title || 'untitled')
			.trim()
			.replace(/[\\/:*?"<>|]+/g, '')
			.replace(/\s+/g, '-')
			.slice(0, 80);
		return `${base || 'untitled'}.${ext}`;
	}

	function download(content: string, type: string, name: string) {
		const url = URL.createObjectURL(new Blob([content], { type }));
		const link = document.createElement('a');
		link.href = url;
		link.download = name;
		link.click();
		setTimeout(() => URL.revokeObjectURL(url), 1000);
	}

	async function exportAs(kind: 'md' | 'html' | 'copy-md' | 'copy-html') {
		exportOpen = false;
		const withTitle = title.trim() && !/^#\s/.test(text) ? `# ${title.trim()}\n\n${text}` : text;
		try {
			if (kind === 'md') download(withTitle, 'text/markdown;charset=utf-8', fileName('md'));
			else if (kind === 'html')
				download(toHtmlDocument(title, text), 'text/html;charset=utf-8', fileName('html'));
			else if (kind === 'copy-md') {
				await navigator.clipboard.writeText(text);
				toast('Markdown copied');
			} else {
				await navigator.clipboard.writeText(renderMarkdown(text));
				toast('HTML copied');
			}
		} catch {
			toast('Could not export', 'error');
		}
	}

	async function jumpTo(id: string) {
		if (!id) return;
		if (view === 'write') {
			setView('split');
			// The preview stops rendering in write view; bring it up to date first.
			rendered = renderMarkdown(text);
			await tick();
		}
		const target = preview?.querySelector<HTMLElement>(`#${CSS.escape(id)}`);
		if (target && preview) preview.scrollTo({ top: target.offsetTop - 12, behavior: 'smooth' });
	}

	function onPreviewClick(event: MouseEvent) {
		// In-document anchors scroll the preview pane, not the whole app.
		const link = (event.target as HTMLElement).closest('a');
		const href = link?.getAttribute('href');
		if (href?.startsWith('#')) {
			event.preventDefault();
			let id = href.slice(1);
			try {
				id = decodeURIComponent(id);
			} catch {
				// Malformed escapes like "#100%": look the raw fragment up instead.
			}
			jumpTo(id);
		}
	}

	const views: { key: MarkdownView; label: string }[] = [
		{ key: 'write', label: 'Write' },
		{ key: 'split', label: 'Split' },
		{ key: 'preview', label: 'Preview' }
	];
</script>

<!-- Drops anywhere in the editor (preview, toolbar, outline) are handled here,
     so the browser never navigates away to a dropped file. -->
<div
	class="md-shell mx-auto w-full px-4 pb-10 sm:px-6"
	class:md-wide={view === 'split'}
	role="presentation"
	ondragover={(event) => {
		if (event.dataTransfer?.types.includes('Files')) event.preventDefault();
	}}
	ondrop={onDrop}
>
	<div class="md-toolbar" role="toolbar" aria-label="Markdown formatting">
		<div class="flex min-w-0 flex-1 flex-wrap items-center gap-0.5">
			{#each actions as group, index (index)}
				{#if index}<span class="mx-1 h-5 w-px bg-line" aria-hidden="true"></span>{/if}
				{#each group as action (action.key)}
					<button
						type="button"
						class="md-tool focus-ring"
						aria-label={action.label}
						title={action.shortcut ? `${action.label} (${action.shortcut})` : action.label}
						disabled={view === 'preview'}
						onmousedown={(event) => event.preventDefault()}
						onclick={action.run}
					>
						<Icon name={action.icon} size={15} />
					</button>
				{/each}
			{/each}
		</div>

		<div class="flex items-center gap-1">
			<button
				type="button"
				class="md-tool focus-ring"
				class:md-tool-on={outline}
				aria-pressed={outline}
				aria-label="Outline"
				title="Outline"
				onclick={() => (outline = !outline)}
			>
				<Icon name="list" size={15} />
			</button>
			<a href="/guide/markdown" class="md-tool focus-ring" aria-label="Markdown guide" title="Markdown guide">
				<Icon name="help" size={15} />
			</a>
			<button
				type="button"
				class="md-tool focus-ring"
				aria-label="Import a .md file"
				title="Import .md (replaces text)"
				onclick={() => fileInput?.click()}
			>
				<Icon name="upload" size={15} />
			</button>
			<div class="relative">
				<button
					type="button"
					class="md-tool focus-ring"
					aria-label="Export"
					aria-haspopup="menu"
					aria-expanded={exportOpen}
					title="Export"
					onclick={() => (exportOpen = !exportOpen)}
				>
					<Icon name="download" size={15} />
				</button>
				{#if exportOpen}
					<button
						type="button"
						class="fixed inset-0 z-40 cursor-default"
						aria-label="Close export menu"
						tabindex="-1"
						onclick={() => (exportOpen = false)}
					></button>
					<div class="hs-menu absolute right-0 top-full z-50 mt-1 w-[200px]" role="menu">
						{#each ([
							{ key: 'md', label: 'Download .md', icon: 'download' },
							{ key: 'html', label: 'Download .html', icon: 'file' },
							{ key: 'copy-md', label: 'Copy markdown', icon: 'copy' },
							{ key: 'copy-html', label: 'Copy HTML', icon: 'code' }
						] as const) as option (option.key)}
							<button
								type="button"
								role="menuitem"
								class="hs-menu-item"
								onclick={() => exportAs(option.key)}
							>
								<Icon name={option.icon} size={14} />
								{option.label}
							</button>
						{/each}
					</div>
				{/if}
			</div>

			<div class="md-views" role="radiogroup" aria-label="Preview mode" title="Toggle preview ({mod}⇧P)">
				{#each views as option (option.key)}
					<button
						type="button"
						role="radio"
						aria-checked={view === option.key}
						class="md-view focus-ring"
						class:md-view-on={view === option.key}
						class:hidden-mobile={option.key === 'split'}
						onclick={() => setView(option.key)}
					>
						{option.label}
					</button>
				{/each}
			</div>
		</div>
	</div>

	<div class="md-body" class:md-has-outline={outline && headings.length > 0}>
		{#if outline}
			<nav class="md-outline" aria-label="Outline">
				<p class="mb-2 font-mono text-[10px] uppercase tracking-wide text-muted">Outline</p>
				<!-- extractHeadings dedupes ids (uniqueSlug adds -1, -2, ...), so the key is unique. -->
				{#each headings as heading (heading.id)}
					<button
						type="button"
						class="block w-full truncate rounded-md px-2 py-1 text-left text-xs hover:bg-base-200"
						style:padding-left="{(heading.depth - 1) * 10 + 8}px"
						onclick={() => jumpTo(heading.id)}
					>
						{heading.text}
					</button>
				{:else}
					<p class="px-2 text-xs text-muted">Add a # heading to see it here.</p>
				{/each}
			</nav>
		{/if}

		<div class="md-panes" data-view={view}>
			<div
				class="md-pane md-write"
				class:md-drop={dragOver}
				hidden={view === 'preview'}
				role="presentation"
				ondragover={(event) => {
					if (event.dataTransfer?.types.includes('Files')) {
						event.preventDefault();
						dragOver = true;
					}
				}}
				ondragleave={() => (dragOver = false)}
			>
				<textarea
					bind:this={textarea}
					value={text}
					class="md-textarea"
					spellcheck="true"
					placeholder={'# Start writing\n\nMarkdown works here. Drop a .md file or an image to add it.'}
					aria-label="Markdown source. Tab indents; press Escape then Tab to leave the editor."
					oninput={onInput}
					onkeydown={onKeydown}
					onblur={() => {
						tabLeaves = false;
						onBlur();
					}}
					onpaste={onPaste}
					onscroll={() => syncFrom('editor')}
					data-testid="md-source"
				></textarea>
			</div>

			{#if view !== 'write'}
				<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
				<div
					bind:this={preview}
					class="md-pane md-preview md-preview-pane"
					role="article"
					aria-label="Preview"
					onscroll={() => syncFrom('preview')}
					onclick={onPreviewClick}
					data-testid="md-preview"
				>
					{#if text.trim()}
						<!-- Safe: renderMarkdown (render.ts) escapes all raw HTML, allowlists
						     link and image URL schemes and escapes every attribute. -->
						{@html rendered}
					{:else}
						<p class="text-muted">Nothing to preview yet.</p>
					{/if}
				</div>
			{/if}
		</div>
	</div>

	<div class="mt-2 flex flex-wrap items-center gap-x-3 font-mono text-[10px] uppercase tracking-wide text-muted">
		<span>{counts.words} words</span>
		<span>{counts.chars} chars</span>
		<span>{counts.minutes} min read</span>
	</div>

	<input bind:this={fileInput} type="file" accept=".md,.markdown,.mdown,.mkd,.txt,text/markdown,text/plain" class="hidden" onchange={onFilePicked} />
	<input bind:this={imageInput} type="file" accept="image/png,image/jpeg,image/gif,image/webp" multiple class="hidden" onchange={onImagePicked} />
</div>
