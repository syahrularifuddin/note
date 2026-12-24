<script lang="ts">
	import { onMount } from 'svelte';
	import { Editor as CoreEditor, type JSONContent } from '@tiptap/core';
	import StarterKit from '@tiptap/starter-kit';
	import Image from '@tiptap/extension-image';
	import TaskList from '@tiptap/extension-task-list';
	import TaskItem from '@tiptap/extension-task-item';
	import { Placeholder } from '@tiptap/extension-placeholder';
	import { TextSelection } from '@tiptap/pm/state';
	import { api } from '$lib/api';
	import Icon from '$lib/components/Icon.svelte';
	import type { IconName } from '$lib/icons';
	import { toast } from '$lib/events';
	import { BgColor, TextColor } from './extensions/colors';
	import { BlockColor } from './extensions/block-color';
	import EmojiPicker from '$lib/components/EmojiPicker.svelte';
	import { Callout } from './extensions/callout';
	import { CodeBlock } from './extensions/code-block';
	import { EditingKeys } from './extensions/keys';
	import { MarkdownPaste } from './extensions/markdown-paste';
	import { Subpage } from './extensions/subpage';
	import { TodoShortcut } from './extensions/todo';
	import { Toggle } from './extensions/toggle';
	import {
		blockAtPos,
		currentBlock,
		insertAtom,
		setBlockColor,
		turnInto,
		type BlockKind
	} from './block-utils';
	import SlashMenu from './SlashMenu.svelte';
	import { filterSlashItems, type SlashItem, type SlashPage } from './slash-items';
	import type { EditorApi } from './types';

	let {
		initialContent,
		pageId,
		onChange,
		onFocus,
		onBlur,
		onExitTitle,
		onNavigate,
		onCreateSubpage,
		onSearch,
		onReady
	}: {
		initialContent: JSONContent;
		pageId: string;
		onChange: (content: JSONContent) => void;
		onFocus: () => void;
		onBlur: () => void;
		onExitTitle: () => void;
		onNavigate: (pageId: string) => void;
		onCreateSubpage: () => Promise<SlashPage | null>;
		onSearch: () => void;
		onReady: (api: EditorApi) => void;
	} = $props();

	let wrapperEl: HTMLDivElement;
	let editorEl: HTMLDivElement;
	let fileInput: HTMLInputElement;

	// The Tiptap instance deliberately lives outside reactive state: proxying a
	// ProseMirror editor breaks identity checks and command dispatch.
	let editor: CoreEditor | null = null;
	let internalChange = false;
	let pendingImagePos: number | null = null;

	type ActiveState = {
		bold: boolean;
		italic: boolean;
		underline: boolean;
		strike: boolean;
		code: boolean;
		link: boolean;
		href: string | null;
		textColor: string | null;
		bgColor: string | null;
		blockColor: string | null;
		kind: BlockKind;
	};

	type Bubble = { left: number; top: number; below: boolean; active: ActiveState };
	type Slash = {
		from: number;
		query: string;
		active: number;
		replace: boolean;
		left: number;
		top: number;
	};
	type Hover = { pos: number; size: number; top: number };
	type BlockMenu = {
		pos: number;
		size: number;
		left: number;
		top: number;
		view: 'main' | 'turn' | 'color';
	};
	type Drag = {
		fromPos: number;
		fromSize: number;
		targetPos: number;
		targetSize: number;
		side: 'before' | 'after';
		targetInList: boolean;
		lineTop: number;
		lineLeft: number;
		lineWidth: number;
	};

	let bubble = $state<Bubble | null>(null);
	let submenu = $state<'textColor' | 'bgColor' | 'turn' | null>(null);
	let linkOpen = $state(false);
	let linkValue = $state('');
	let slash = $state<Slash | null>(null);
	let hover = $state<Hover | null>(null);
	let blockMenu = $state<BlockMenu | null>(null);
	let drag = $state<Drag | null>(null);
	let emojiPicker = $state<{ pos: number; left: number; top: number } | null>(null);

	const slashItems = $derived(slash ? filterSlashItems(slash.query) : []);

	const COLOR_OPTIONS = [
		{ token: 'brand', label: 'Green' },
		{ token: 'teal', label: 'Orange' },
		{ token: 'lilac', label: 'Blue' },
		{ token: 'rose', label: 'Red' },
		{ token: 'muted', label: 'Grey' }
	] as const;

	const TURN_OPTIONS: { kind: BlockKind; label: string; icon: IconName }[] = [
		{ kind: 'paragraph', label: 'Text', icon: 'type' },
		{ kind: 'h1', label: 'Heading 1', icon: 'heading' },
		{ kind: 'h2', label: 'Heading 2', icon: 'heading' },
		{ kind: 'h3', label: 'Heading 3', icon: 'heading' },
		{ kind: 'bullet', label: 'Bulleted list', icon: 'list' },
		{ kind: 'ordered', label: 'Numbered list', icon: 'listOrdered' },
		{ kind: 'todo', label: 'To-do list', icon: 'todo' },
		{ kind: 'toggle', label: 'Toggle', icon: 'toggle' },
		{ kind: 'quote', label: 'Quote', icon: 'quote' },
		{ kind: 'callout', label: 'Callout', icon: 'callout' },
		{ kind: 'code', label: 'Code block', icon: 'codeBlock' }
	];

	// ---------- editor setup ----------

	async function uploadImage(file: File) {
		try {
			const result = await api.upload(file);
			return result.url;
		} catch (err) {
			toast(err instanceof Error ? err.message : 'Upload failed', 'error');
			return null;
		}
	}

	onMount(() => {
		editor = new CoreEditor({
			element: editorEl,
			content: initialContent,
			extensions: [
				StarterKit.configure({
					heading: { levels: [1, 2, 3] },
					codeBlock: false,
					link: {
						openOnClick: false,
						autolink: true,
						linkOnPaste: true,
						HTMLAttributes: { rel: 'noopener noreferrer nofollow', target: '_blank' },
						isAllowedUri: (url, { defaultValidate }) =>
							/^(https?:\/\/|mailto:)/i.test(url.trim()) && defaultValidate(url)
					}
				}),
				Image.configure({
					inline: false,
					allowBase64: false,
					HTMLAttributes: { class: 'hs-image' }
				}),
				TaskList,
				TaskItem.configure({ nested: true }),
				Placeholder.configure({
					showOnlyCurrent: true,
					includeChildren: false,
					emptyNodeClass: 'is-empty',
					placeholder: ({ node }) => {
						if (node.type.name === 'heading') return `Heading ${node.attrs.level}`;
						// a ::before would draw over the code block header
						if (node.type.name === 'codeBlock') return '';
						return "Type '/' for commands";
					}
				}),
				CodeBlock,
				TextColor,
				BgColor,
				BlockColor,
				Toggle,
				Callout,
				Subpage.configure({
					onNavigate: (id: string) => onNavigate(id)
				}),
				EditingKeys.configure({
					onSearch: () => onSearch(),
					onLink: () => openLinkFromKeyboard(),
					onExitTitle: () => onExitTitle()
				}),
				TodoShortcut,
				MarkdownPaste.configure({ uploadImage })
			],
			editorProps: {
				attributes: { class: 'hs-editor', spellcheck: 'true' }
			},
			onUpdate: ({ editor: instance }) => {
				if (!internalChange) onChange(instance.getJSON() as JSONContent);
				updateBubble();
				updateSlash();
			},
			onSelectionUpdate: () => {
				updateBubble();
				updateSlash();
			},
			onFocus: () => onFocus(),
			onBlur: () => {
				onBlur();
				slash = null;
				submenu = null;
				linkOpen = false;
				// The bubble stays put when focus moves into it (link input);
				// it goes away when focus leaves the editor for anywhere else,
				// e.g. the search palette.
				setTimeout(() => {
					const active = document.activeElement;
					if (!(active instanceof Element) || !active.closest('[data-editor-chrome]')) {
						bubble = null;
					}
				}, 0);
			}
		});

		onReady({ focus, focusStart, setContent, syncSubpages });

		window.addEventListener('keydown', onWindowKeydown, true);
		window.addEventListener('pointerdown', onWindowPointerDown, true);
		window.addEventListener('scroll', hideOnScroll, true);
		window.addEventListener('note-callout-emoji', onCalloutEmoji as EventListener);

		return () => {
			window.removeEventListener('keydown', onWindowKeydown, true);
			window.removeEventListener('pointerdown', onWindowPointerDown, true);
			window.removeEventListener('scroll', hideOnScroll, true);
			window.removeEventListener('note-callout-emoji', onCalloutEmoji as EventListener);
			editor?.destroy();
			editor = null;
		};
	});

	export function focus() {
		editor?.chain().focus().run();
	}

	export function focusStart() {
		if (!editor) return;
		if (editor.state.doc.childCount === 0) {
			editor.chain().insertContentAt(0, { type: 'paragraph' }).run();
		}
		const selection = TextSelection.near(editor.state.doc.resolve(1));
		editor.chain().focus().setTextSelection(selection.from).run();
	}

	export function setContent(content: JSONContent) {
		if (!editor) return;
		internalChange = true;
		try {
			editor.commands.setContent(content, { emitUpdate: false });
		} finally {
			internalChange = false;
		}
		bubble = null;
		slash = null;
		hover = null;
	}

	/** Update sub-page links whose page was renamed elsewhere. */
	export function syncSubpages(meta: Map<string, { title: string; icon: string | null }>) {
		if (!editor) return;
		const { tr } = editor.state;
		let changed = false;
		editor.state.doc.descendants((node, pos) => {
			if (node.type.name !== 'subpage') return;
			const next = meta.get(String(node.attrs.pageId));
			if (!next) return;
			if (next.title === node.attrs.title && next.icon === node.attrs.icon) return;
			tr.setNodeMarkup(pos, undefined, {
				...node.attrs,
				title: next.title,
				icon: next.icon
			});
			changed = true;
		});
		if (!changed) return;
		internalChange = true;
		try {
			editor.view.dispatch(tr);
		} finally {
			internalChange = false;
		}
	}

	// ---------- selection bubble ----------

	function computeActive(): ActiveState {
		if (!editor) {
			return {
				bold: false,
				italic: false,
				underline: false,
				strike: false,
				code: false,
				link: false,
				href: null,
				textColor: null,
				bgColor: null,
				blockColor: null,
				kind: 'paragraph'
			};
		}
		const kind: BlockKind = editor.isActive('heading')
			? (`h${editor.getAttributes('heading').level}` as BlockKind)
			: editor.isActive('bulletList')
				? 'bullet'
				: editor.isActive('orderedList')
					? 'ordered'
					: editor.isActive('taskList')
						? 'todo'
						: editor.isActive('blockquote')
							? 'quote'
							: editor.isActive('codeBlock')
								? 'code'
								: editor.isActive('callout')
									? 'callout'
									: editor.isActive('toggle')
										? 'toggle'
										: 'paragraph';
		const block = currentBlock(editor);
		return {
			bold: editor.isActive('bold'),
			italic: editor.isActive('italic'),
			underline: editor.isActive('underline'),
			strike: editor.isActive('strike'),
			code: editor.isActive('code'),
			link: editor.isActive('link'),
			href: editor.getAttributes('link').href ?? null,
			textColor: editor.getAttributes('textColor').color ?? null,
			bgColor: editor.getAttributes('bgColor').color ?? null,
			blockColor: (block?.node.attrs.bg as string | null) ?? null,
			kind
		};
	}

	function updateBubble() {
		if (!editor) return;
		const { from, to, empty } = editor.state.selection;
		if (empty) {
			bubble = null;
			submenu = null;
			linkOpen = false;
			return;
		}
		const start = editor.view.coordsAtPos(from);
		const end = editor.view.coordsAtPos(to);
		const center = (start.left + end.right) / 2;
		const left = Math.max(170, Math.min(center, window.innerWidth - 170));
		const above = Math.min(start.top, end.top) - 10;
		const below = Math.max(start.bottom, end.bottom) + 10;
		const useBelow = above < 70;
		bubble = {
			left,
			top: useBelow ? below : above,
			below: useBelow,
			active: computeActive()
		};
	}

	function openLinkFromKeyboard() {
		if (!editor) return;
		updateBubble();
		if (!bubble) return;
		linkOpen = true;
		linkValue = bubble.active.href ?? '';
		submenu = null;
		setTimeout(() => {
			const input = document.querySelector<HTMLInputElement>('[data-link-input]');
			input?.focus();
			input?.select();
		}, 20);
	}

	// ---------- slash menu ----------

	function updateSlash() {
		if (!editor) return;
		const { selection, doc } = editor.state;
		if (!selection.empty) {
			slash = null;
			return;
		}
		const caret = selection.from;

		if (slash) {
			if (caret < slash.from || doc.resolve(caret).parent.type.name === 'codeBlock') {
				slash = null;
				return;
			}
			const start = doc.resolve(slash.from);
			const end = doc.resolve(caret);
			if (start.parent !== end.parent) {
				slash = null;
				return;
			}
			const raw = doc.textBetween(slash.from, caret, '\n', '\0');
			const query = raw.startsWith('/') ? raw.slice(1) : raw;
			if (!/^[\p{L}\p{N}_]*$/u.test(query) || query.length > 24) {
				slash = null;
				return;
			}
			const coords = editor.view.coordsAtPos(slash.from);
			slash = { ...slash, query, active: 0, left: coords.left, top: coords.bottom + 6 };
			return;
		}

		if (caret < 1) return;
		if (doc.textBetween(caret - 1, caret) !== '/') return;
		const caretPos = doc.resolve(caret);
		if (!caretPos.parent.isTextblock) return;
		// Slash commands are prose-only; a code block is literal text.
		if (caretPos.parent.type.name === 'codeBlock') return;
		const before =
			caret - 1 > caretPos.start() ? doc.textBetween(caret - 2, caret - 1) : '';
		if (before && !/\s/.test(before)) return;
		const replace = caret - 1 === caretPos.start();
		openSlashAt(caret - 1, replace);
	}

	function openSlashAt(from: number, replace: boolean) {
		if (!editor) return;
		const coords = editor.view.coordsAtPos(from);
		slash = {
			from,
			query: '',
			active: 0,
			replace,
			left: coords.left,
			top: coords.bottom + 6
		};
	}

	function pickSlash(item: SlashItem) {
		if (!editor || !slash) return;
		const range = { from: slash.from, to: editor.state.selection.from };
		const replace = slash.replace;
		slash = null;
		void item.run({
			editor,
			range,
			replace,
			pickImage: (pos) => {
				pendingImagePos = pos;
				fileInput.click();
			},
			createSubpage: () => onCreateSubpage()
		});
	}

	async function onFilePicked(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = '';
		if (!file || !editor || pendingImagePos === null) return;
		const pos = pendingImagePos;
		pendingImagePos = null;
		const url = await uploadImage(file);
		if (!url) return;
		insertAtom(editor, pos, { type: 'image', attrs: { src: url, alt: file.name } });
	}

	// ---------- block handle ----------

	function draggableBlockAt(pos: number) {
		if (!editor) return null;
		const nodePos = editor.state.doc.resolve(pos);
		for (let depth = nodePos.depth; depth > 0; depth--) {
			const node = nodePos.node(depth);
			if (node.type.name === 'listItem' || node.type.name === 'taskItem') {
				return { pos: nodePos.before(depth), node, depth };
			}
		}
		return blockAtPos(editor, pos);
	}

	function onMouseMove(event: MouseEvent) {
		if (!editor || drag) return;
		// Moving onto the gutter buttons must not clear the block they belong to.
		if ((event.target as HTMLElement | null)?.closest('[data-editor-chrome]')) return;
		// Clamp x into the editor: posAtCoords returns null in the left gutter, which would
		// hide the handle while the mouse travels toward it.
		const bounds = editor.view.dom.getBoundingClientRect();
		const left = Math.min(Math.max(event.clientX, bounds.left + 1), bounds.right - 1);
		const found = editor.view.posAtCoords({ left, top: event.clientY });
		if (!found) {
			hover = null;
			return;
		}
		const block = draggableBlockAt(found.pos);
		if (!block) {
			hover = null;
			return;
		}
		const coords = editor.view.coordsAtPos(block.pos + 1);
		const rect = wrapperEl.getBoundingClientRect();
		hover = { pos: block.pos, size: block.node.nodeSize, top: coords.top - rect.top - 4 };
	}

	function insertBelowHover() {
		if (!editor || !hover) return;
		const node = editor.state.doc.nodeAt(hover.pos);
		if (!node) return;
		const name = node.type.name;
		const sibling: JSONContent =
			name === 'listItem'
				? { type: 'listItem', content: [{ type: 'paragraph' }] }
				: name === 'taskItem'
					? { type: 'taskItem', attrs: { checked: false }, content: [{ type: 'paragraph' }] }
					: { type: 'paragraph' };
		const at = hover.pos + node.nodeSize;
		editor.chain().insertContentAt(at, sibling).run();
		const caret = at + (/listItem/.test(name) ? 2 : 1);
		editor.chain().focus().setTextSelection(caret).run();
		openSlashAt(caret, true);
		hover = null;
	}

	function openBlockMenu() {
		if (!editor || !hover) return;
		const rect = wrapperEl.getBoundingClientRect();
		blockMenu = {
			pos: hover.pos,
			size: hover.size,
			left: rect.left + 52,
			top: rect.top + hover.top,
			view: 'main'
		};
		hover = null;
	}

	function onGripPointerDown(event: PointerEvent) {
		event.preventDefault();
		event.stopPropagation();
		if (!editor || !hover) return;
		const fromPos = hover.pos;
		const fromSize = hover.size;
		const startX = event.clientX;
		const startY = event.clientY;
		let active = false;

		const onMove = (moveEvent: PointerEvent) => {
			if (!active) {
				if (Math.hypot(moveEvent.clientX - startX, moveEvent.clientY - startY) < 5) return;
				active = true;
				document.body.style.userSelect = 'none';
			}
			const found = editor!.view.posAtCoords({
				left: moveEvent.clientX,
				top: moveEvent.clientY
			});
			if (!found) {
				drag = null;
				return;
			}
			const target = draggableBlockAt(found.pos);
			if (!target || target.pos === fromPos) {
				drag = null;
				return;
			}
			const top = editor!.view.coordsAtPos(target.pos + 1).top;
			const bottom = editor!.view.coordsAtPos(
				target.pos + target.node.nodeSize - 1
			).bottom;
			const side = moveEvent.clientY < (top + bottom) / 2 ? 'before' : 'after';
			const contentRect = editorEl.getBoundingClientRect();
			drag = {
				fromPos,
				fromSize,
				targetPos: target.pos,
				targetSize: target.node.nodeSize,
				side,
				targetInList: target.node.type.name === 'listItem' || target.node.type.name === 'taskItem',
				lineTop: side === 'before' ? top - 1 : bottom + 1,
				lineLeft: contentRect.left,
				lineWidth: contentRect.width
			};
		};

		const onUp = () => {
			window.removeEventListener('pointermove', onMove);
			window.removeEventListener('pointerup', onUp);
			document.body.style.userSelect = '';
			if (!active) {
				openBlockMenu();
				return;
			}
			const current = drag;
			drag = null;
			if (current) performMove(current);
		};

		window.addEventListener('pointermove', onMove);
		window.addEventListener('pointerup', onUp);
	}

	function performMove(move: Drag) {
		if (!editor) return;
		const { state } = editor;
		const end = move.fromPos + move.fromSize;
		const node = state.doc.nodeAt(move.fromPos);
		if (!node) return;
		const isListItem = node.type.name === 'listItem' || node.type.name === 'taskItem';

		const rawInsert = move.side === 'before' ? move.targetPos : move.targetPos + move.targetSize;
		if (rawInsert >= move.fromPos && rawInsert <= end) return;

		let deleteFrom = move.fromPos;
		let deleteTo = end;
		// ProseMirror keeps a list valid by leaving an empty item behind when the
		// last one is deleted. Drop the now-empty nested list with it instead.
		try {
			const resolved = state.doc.resolve(move.fromPos);
			const parent = resolved.parent;
			if (
				(parent.type.name === 'bulletList' ||
					parent.type.name === 'orderedList' ||
					parent.type.name === 'taskList') &&
				parent.childCount === 1
			) {
				deleteFrom = resolved.before(resolved.depth);
				deleteTo = deleteFrom + parent.nodeSize;
			}
		} catch {
			/* fall back to the item itself */
		}

		const tr = state.tr;
		tr.delete(deleteFrom, deleteTo);
		const pos = Math.max(0, Math.min(tr.mapping.map(rawInsert), tr.doc.content.size));

		try {
			// A list item dropped outside a list becomes its contents, not an
			// invalid orphan `li`.
			if (isListItem && !move.targetInList) tr.replaceWith(pos, pos, node.content);
			else if (isListItem) tr.replaceWith(pos, pos, node);
			else tr.replace(pos, pos, state.doc.slice(move.fromPos, end));
		} catch {
			toast('That block cannot be dropped there', 'error');
			return;
		}
		if (tr.docChanged) editor.view.dispatch(tr.scrollIntoView());
	}

	function deleteBlock() {
		if (!editor || !blockMenu) return;
		editor
			.chain()
			.focus()
			.deleteRange({ from: blockMenu.pos, to: blockMenu.pos + blockMenu.size })
			.run();
		blockMenu = null;
	}

	function duplicateBlock() {
		if (!editor || !blockMenu) return;
		const node = editor.state.doc.nodeAt(blockMenu.pos);
		if (!node) return;
		editor.chain().insertContentAt(blockMenu.pos + blockMenu.size, node.toJSON()).run();
		blockMenu = null;
	}

	function turnBlock(kind: BlockKind) {
		if (!editor || !blockMenu) return;
		editor.chain().focus().setTextSelection(blockMenu.pos + 1).run();
		turnInto(editor, kind);
		blockMenu = null;
	}

	function colorBlock(token: string | null) {
		if (!editor || !blockMenu) return;
		editor.chain().focus().setTextSelection(blockMenu.pos + 1).run();
		setBlockColor(editor, token);
		blockMenu = null;
	}

	// ---------- global listeners ----------

	function onWindowKeydown(event: KeyboardEvent) {
		if (!editor) return;
		if (slash) {
			const items = slashItems;
			if (event.key === 'ArrowDown') {
				event.preventDefault();
				event.stopPropagation();
				slash = { ...slash, active: items.length ? (slash.active + 1) % items.length : 0 };
				return;
			}
			if (event.key === 'ArrowUp') {
				event.preventDefault();
				event.stopPropagation();
				slash = {
					...slash,
					active: items.length ? (slash.active - 1 + items.length) % items.length : 0
				};
				return;
			}
			if (event.key === 'Enter' || event.key === 'Tab') {
				if (items.length) {
					event.preventDefault();
					event.stopPropagation();
					pickSlash(items[Math.min(slash.active, items.length - 1)]);
				}
				return;
			}
			if (event.key === 'Escape') {
				event.preventDefault();
				event.stopPropagation();
				slash = null;
				return;
			}
		}
		if (event.key === 'Escape') {
			submenu = null;
			linkOpen = false;
			blockMenu = null;
			emojiPicker = null;
		}
	}

	function onWindowPointerDown(event: PointerEvent) {
		const target = event.target as HTMLElement | null;
		if (!target) return;
		if (!target.closest('[data-editor-chrome]') && !wrapperEl.contains(target)) {
			bubble = null;
			submenu = null;
			linkOpen = false;
			blockMenu = null;
		}
	}

	function hideOnScroll(event: Event) {
		// Captured on window, so this also sees the emoji list's own scrolling.
		if (event.target instanceof Element && event.target.closest('[data-emoji-picker]')) return;
		hover = null;
		bubble = null;
		slash = null;
		drag = null;
		emojiPicker = null;
	}

	function onCalloutEmoji(event: Event) {
		const detail = (event as CustomEvent<{ pos: number; anchor: DOMRect }>).detail;
		if (!detail || typeof detail.pos !== 'number') return;
		emojiPicker = {
			pos: detail.pos,
			left: Math.max(8, Math.min(detail.anchor.left, window.innerWidth - 330)),
			top: Math.max(8, Math.min(detail.anchor.bottom + 6, window.innerHeight - 370))
		};
	}

	function chooseCalloutEmoji(emoji: string) {
		if (!editor || !emojiPicker) return;
		const node = editor.state.doc.nodeAt(emojiPicker.pos);
		if (node) {
			editor.view.dispatch(
				editor.view.state.tr.setNodeMarkup(emojiPicker.pos, undefined, {
					...node.attrs,
					emoji
				})
			);
		}
		emojiPicker = null;
	}

	// ---------- toolbar commands ----------

	function toggleMark(mark: 'bold' | 'italic' | 'underline' | 'strike' | 'code') {
		editor?.chain().focus().toggleMark(mark).run();
	}

	function setTextColor(token: string) {
		if (!editor) return;
		if (editor.isActive('textColor', { color: token })) {
			editor.chain().focus().unsetMark('textColor').run();
		} else {
			editor.chain().focus().setMark('textColor', { color: token }).run();
		}
		submenu = null;
	}

	function setBgColor(token: string) {
		if (!editor) return;
		if (editor.isActive('bgColor', { color: token })) {
			editor.chain().focus().unsetMark('bgColor').run();
		} else {
			editor.chain().focus().setMark('bgColor', { color: token }).run();
		}
		submenu = null;
	}

	function applyLink() {
		if (!editor) return;
		let href = linkValue.trim();
		if (!href) return;
		if (!/^[a-z]+:/i.test(href) && !href.startsWith('/') && !href.startsWith('#')) {
			href = `https://${href}`;
		}
		if (!/^(https?:\/\/|mailto:)/i.test(href)) {
			toast('Links only support http, https and mailto', 'error');
			return;
		}
		editor.chain().focus().extendMarkRange('link').setLink({ href }).run();
		linkOpen = false;
	}

	function removeLink() {
		editor?.chain().focus().extendMarkRange('link').unsetLink().run();
		linkOpen = false;
	}

	function selectTurn(kind: BlockKind) {
		if (!editor) return;
		turnInto(editor, kind);
		submenu = null;
	}

	function kindLabel(kind: BlockKind) {
		return TURN_OPTIONS.find((option) => option.kind === kind)?.label ?? 'Text';
	}
</script>

<div
	class="relative mx-auto w-full max-w-[760px] px-4 pb-24 sm:px-6 lg:pl-16"
	role="group"
	aria-label="Page body"
	bind:this={wrapperEl}
	onmousemove={onMouseMove}
	onmouseleave={() => (hover = null)}
>
	<div bind:this={editorEl} class="min-h-[50vh]" data-testid="editor"></div>

	{#if hover && !drag}
		<div
			class="absolute z-20 hidden items-center gap-0.5 rounded-lg text-muted lg:flex"
			style:top="{hover.top}px"
			style:left="4px"
			data-editor-chrome
			aria-hidden="false"
		>
			<button
				type="button"
				class="focus-ring grid h-6 w-6 place-items-center rounded-md bg-card/0 hover:bg-base-200"
				title="Add a block below"
				aria-label="Add a block below"
				onmousedown={(event) => event.preventDefault()}
				onclick={insertBelowHover}
			>
				<Icon name="plus" size={15} />
			</button>
			<button
				type="button"
				class="focus-ring grid h-6 w-6 place-items-center rounded-md hover:bg-base-200"
				title="Drag to move, click for options"
				aria-label="Block options"
				onpointerdown={onGripPointerDown}
				data-testid="block-grip"
			>
				<Icon name="grip" size={15} />
			</button>
		</div>
	{/if}

	{#if drag}
		<div
			class="pointer-events-none fixed z-[70] h-[2px] rounded-full bg-brand"
			style:top="{drag.lineTop}px"
			style:left="{drag.lineLeft}px"
			style:width="{drag.lineWidth}px"
		></div>
	{/if}

	<input
		bind:this={fileInput}
		type="file"
		accept="image/png,image/jpeg,image/gif,image/webp"
		class="hidden"
		onchange={onFilePicked}
	/>
</div>

{#if emojiPicker}
	<button
		type="button"
		class="fixed inset-0 z-[69] cursor-default"
		aria-label="Close icon picker"
		tabindex="-1"
		onclick={() => (emojiPicker = null)}
	></button>
	<div
		class="hs-menu fixed z-[70] w-[312px] p-2"
		style:left="{emojiPicker.left}px"
		style:top="{emojiPicker.top}px"
		role="dialog"
		aria-label="Callout icon"
		data-emoji-picker
	>
		<EmojiPicker onPick={chooseCalloutEmoji} onClose={() => (emojiPicker = null)} />
	</div>
{/if}

{#if slash}
	<SlashMenu
		items={slashItems}
		active={Math.min(slash.active, Math.max(slashItems.length - 1, 0))}
		left={slash.left}
		top={slash.top}
		onPick={pickSlash}
		onHover={(index) => slash && (slash = { ...slash, active: index })}
	/>
{/if}

{#if bubble}
	<div
		class="fixed z-[65]"
		style:left="{bubble.left}px"
		style:top="{bubble.top}px"
		style:transform="translate(-50%, {bubble.below ? '0' : '-100%'})"
		data-editor-chrome
		role="toolbar"
		aria-label="Text formatting"
		tabindex="-1"
		onmousedown={(event) => event.preventDefault()}
		data-testid="bubble-toolbar"
	>
		<div class="hs-menu flex items-center gap-0.5 px-1 py-1">
			<button
				type="button"
				class="toolbar-btn {bubble.active.bold ? 'is-active' : ''}"
				aria-label="Bold"
				title="Bold"
				onclick={() => toggleMark('bold')}
			>
				<Icon name="bold" size={15} />
			</button>
			<button
				type="button"
				class="toolbar-btn {bubble.active.italic ? 'is-active' : ''}"
				aria-label="Italic"
				title="Italic"
				onclick={() => toggleMark('italic')}
			>
				<Icon name="italic" size={15} />
			</button>
			<button
				type="button"
				class="toolbar-btn {bubble.active.underline ? 'is-active' : ''}"
				aria-label="Underline"
				title="Underline"
				onclick={() => toggleMark('underline')}
			>
				<Icon name="underline" size={15} />
			</button>
			<button
				type="button"
				class="toolbar-btn {bubble.active.strike ? 'is-active' : ''}"
				aria-label="Strikethrough"
				title="Strikethrough"
				onclick={() => toggleMark('strike')}
			>
				<Icon name="strike" size={15} />
			</button>
			<button
				type="button"
				class="toolbar-btn {bubble.active.code ? 'is-active' : ''}"
				aria-label="Inline code"
				title="Inline code"
				onclick={() => toggleMark('code')}
			>
				<Icon name="code" size={15} />
			</button>

			<span class="mx-0.5 h-5 w-px bg-line"></span>

			<button
				type="button"
				class="toolbar-btn {bubble.active.link ? 'is-active' : ''}"
				aria-label="Link"
				title="Link (Cmd/Ctrl+K)"
				onclick={() => {
					linkOpen = !linkOpen;
					linkValue = bubble?.active.href ?? '';
					submenu = null;
					if (linkOpen) {
						setTimeout(() => {
							const input = document.querySelector<HTMLInputElement>('[data-link-input]');
							input?.focus();
							input?.select();
						}, 20);
					}
				}}
			>
				<Icon name="link" size={15} />
			</button>

			<button
				type="button"
				class="toolbar-btn {bubble.active.textColor ? 'is-active' : ''}"
				aria-label="Text colour"
				title="Text colour"
				onclick={() => {
					submenu = submenu === 'textColor' ? null : 'textColor';
					linkOpen = false;
				}}
			>
				<Icon name="palette" size={15} />
			</button>
			<button
				type="button"
				class="toolbar-btn {bubble.active.bgColor ? 'is-active' : ''}"
				aria-label="Background colour"
				title="Background colour"
				onclick={() => {
					submenu = submenu === 'bgColor' ? null : 'bgColor';
					linkOpen = false;
				}}
			>
				<span class="text-[13px] font-semibold">A</span>
			</button>

			<span class="mx-0.5 h-5 w-px bg-line"></span>

			<button
				type="button"
				class="flex items-center gap-1 rounded-lg px-2 py-1 text-[12.5px] hover:bg-base-200"
				title="Turn into"
				onclick={() => {
					submenu = submenu === 'turn' ? null : 'turn';
					linkOpen = false;
				}}
			>
				<span class="max-w-[92px] truncate text-muted">{kindLabel(bubble.active.kind)}</span>
				<Icon name="chevronDown" size={12} class="text-muted" />
			</button>
		</div>

		{#if linkOpen}
			<div class="hs-menu absolute left-1/2 top-full mt-2 w-[300px] -translate-x-1/2 p-2">
				<form
					class="flex items-center gap-1.5"
					onsubmit={(event) => {
						event.preventDefault();
						applyLink();
					}}
				>
					<input
						data-link-input
						bind:value={linkValue}
						placeholder="Paste or type a link"
						class="min-w-0 flex-1 rounded-lg border border-line bg-base-100 px-2.5 py-1.5 text-sm outline-none focus:border-brand"
					/>
					<button
						type="submit"
						class="rounded-selector bg-brand px-3 py-1.5 text-xs font-medium text-primary-content"
					>
						Apply
					</button>
					{#if bubble.active.link}
						<button
							type="button"
							class="rounded-lg p-1.5 text-muted hover:bg-base-200"
							title="Remove link"
							onclick={removeLink}
						>
							<Icon name="unlink" size={15} />
						</button>
					{/if}
				</form>
			</div>
		{/if}

		{#if submenu === 'textColor' || submenu === 'bgColor'}
			<div class="hs-menu absolute left-1/2 top-full mt-2 w-[176px] -translate-x-1/2">
				{#each COLOR_OPTIONS as option (option.token)}
					<button
						type="button"
						class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-base-200"
						onclick={() =>
							submenu === 'textColor' ? setTextColor(option.token) : setBgColor(option.token)}
					>
						<span
							class="h-4 w-4 rounded-full border border-line"
							class:hs-bg-brand={option.token === 'brand'}
							class:hs-bg-teal={option.token === 'teal'}
							class:hs-bg-lilac={option.token === 'lilac'}
							class:hs-bg-rose={option.token === 'rose'}
							class:hs-bg-muted={option.token === 'muted'}
						></span>
						{option.label}
					</button>
				{/each}
				<button
					type="button"
					class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm text-muted hover:bg-base-200"
					onclick={() => {
						editor?.chain().focus().unsetMark(submenu === 'textColor' ? 'textColor' : 'bgColor').run();
						submenu = null;
					}}
				>
					<Icon name="close" size={14} />
					Default
				</button>
			</div>
		{/if}

		{#if submenu === 'turn'}
			<div class="hs-menu absolute left-1/2 top-full mt-2 w-[210px] -translate-x-1/2">
				{#each TURN_OPTIONS as option (option.kind)}
					<button
						type="button"
						class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-base-200 {option.kind ===
						bubble.active.kind
							? 'text-brand'
							: ''}"
						onclick={() => selectTurn(option.kind)}
					>
						<Icon name={option.icon} size={14} class="text-muted" />
						{option.label}
					</button>
				{/each}
			</div>
		{/if}
	</div>
{/if}

{#if blockMenu}
	<button
		type="button"
		class="fixed inset-0 z-[64] cursor-default"
		aria-label="Close block menu"
		tabindex="-1"
		onclick={() => (blockMenu = null)}
	></button>
	<div
		class="hs-menu fixed z-[66] w-[212px]"
		style:left="{Math.min(blockMenu.left, window.innerWidth - 224)}px"
		style:top="{Math.min(blockMenu.top, window.innerHeight - 300)}px"
		role="menu"
		data-editor-chrome
	>
		{#if blockMenu.view === 'main'}
			<button type="button" class="menu-item" onclick={deleteBlock}>
				<Icon name="trash" size={14} />
				Delete
			</button>
			<button type="button" class="menu-item" onclick={duplicateBlock}>
				<Icon name="copy" size={14} />
				Duplicate
			</button>
			<button
				type="button"
				class="menu-item justify-between"
				onclick={() => blockMenu && (blockMenu = { ...blockMenu, view: 'turn' })}
			>
				<span class="flex items-center gap-2"><Icon name="type" size={14} />Turn into</span>
				<Icon name="chevronRight" size={13} />
			</button>
			<button
				type="button"
				class="menu-item justify-between"
				onclick={() => blockMenu && (blockMenu = { ...blockMenu, view: 'color' })}
			>
				<span class="flex items-center gap-2"><Icon name="palette" size={14} />Colour</span>
				<Icon name="chevronRight" size={13} />
			</button>
		{:else if blockMenu.view === 'turn'}
			<button
				type="button"
				class="menu-item text-muted"
				onclick={() => blockMenu && (blockMenu = { ...blockMenu, view: 'main' })}
			>
				<Icon name="arrowLeft" size={14} />
				Back
			</button>
			{#each TURN_OPTIONS as option (option.kind)}
				<button type="button" class="menu-item" onclick={() => turnBlock(option.kind)}>
					<Icon name={option.icon} size={14} />
					{option.label}
				</button>
			{/each}
		{:else}
			<button
				type="button"
				class="menu-item text-muted"
				onclick={() => blockMenu && (blockMenu = { ...blockMenu, view: 'main' })}
			>
				<Icon name="arrowLeft" size={14} />
				Back
			</button>
			{#each COLOR_OPTIONS as option (option.token)}
				<button
					type="button"
					class="menu-item"
					onclick={() => colorBlock(option.token)}
				>
					<span
						class="h-4 w-4 rounded-full border border-line"
						class:hs-bg-brand={option.token === 'brand'}
						class:hs-bg-teal={option.token === 'teal'}
						class:hs-bg-lilac={option.token === 'lilac'}
						class:hs-bg-rose={option.token === 'rose'}
						class:hs-bg-muted={option.token === 'muted'}
					></span>
					{option.label}
				</button>
			{/each}
			<button type="button" class="menu-item text-muted" onclick={() => colorBlock(null)}>
				<Icon name="close" size={14} />
				Default
			</button>
		{/if}
	</div>
{/if}
