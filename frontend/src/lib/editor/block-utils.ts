import type { Editor, JSONContent } from '@tiptap/core';
import type { Node as PMNode } from '@tiptap/pm/model';

export type BlockInfo = { pos: number; node: PMNode; depth: number };

/** The textblock containing the caret (paragraph, heading, code block…). */
export function currentBlock(editor: Editor): BlockInfo | null {
	const { $from } = editor.state.selection;
	for (let depth = $from.depth; depth > 0; depth--) {
		const node = $from.node(depth);
		if (node.isTextblock) {
			return { pos: $from.before(depth), node, depth };
		}
	}
	return null;
}

/** The nearest block-ish node at a document position, for the gutter handle. */
export function blockAtPos(editor: Editor, pos: number): BlockInfo | null {
	const $pos = editor.state.doc.resolve(pos);
	for (let depth = $pos.depth; depth > 0; depth--) {
		const node = $pos.node(depth);
		const name = node.type.name;
		if (
			name === 'listItem' ||
			name === 'taskItem' ||
			name === 'paragraph' ||
			name === 'heading' ||
			name === 'codeBlock' ||
			name === 'blockquote' ||
			name === 'horizontalRule' ||
			name === 'image' ||
			name === 'toggle' ||
			name === 'callout' ||
			name === 'subpage'
		) {
			return { pos: $pos.before(depth), node, depth };
		}
	}
	return null;
}

/** Depth-first offset from the start of a block to its first editable text. */
function caretOffset(node: JSONContent): number {
	switch (node.type) {
		case 'paragraph':
		case 'heading':
		case 'codeBlock':
			return 1;
		case 'blockquote':
		case 'toggle':
		case 'callout':
			return 2;
		case 'bulletList':
		case 'orderedList':
		case 'taskList':
			return 3;
		default:
			return 0;
	}
}

function nodeSize(editor: Editor, node: JSONContent) {
	try {
		return editor.schema.nodeFromJSON(node).nodeSize;
	} catch {
		return 1;
	}
}

function focusAfter(editor: Editor, pos: number, node: JSONContent) {
	const offset = caretOffset(node);
	if (offset > 0) {
		const target = Math.min(pos + offset, editor.state.doc.content.size);
		editor.chain().focus().setTextSelection(target).run();
		return;
	}
	// Atom blocks (image, divider, sub-page): keep a paragraph ready below.
	const after = pos + nodeSize(editor, node);
	editor
		.chain()
		.insertContentAt(after, { type: 'paragraph' })
		.focus()
		.setTextSelection(Math.min(after + 1, editor.state.doc.content.size))
		.run();
}

/**
 * Replaces the slash query with the chosen block, either by converting the
 * current empty block or by inserting below it.
 */
export function placeBlock(
	editor: Editor,
	range: { from: number; to: number },
	node: JSONContent,
	replace: boolean
) {
	editor.chain().focus().deleteRange(range).run();
	const anchor = currentBlock(editor);
	if (!anchor) return;

	const at = replace ? anchor.pos : anchor.pos + anchor.node.nodeSize;
	if (replace) {
		editor
			.chain()
			.insertContentAt({ from: anchor.pos, to: anchor.pos + anchor.node.nodeSize }, node)
			.run();
	} else {
		editor.chain().insertContentAt(at, node).run();
	}
	focusAfter(editor, at, node);
}

/** Deletes the slash query and returns where an async-inserted block goes. */
export function insertionPoint(
	editor: Editor,
	range: { from: number; to: number },
	replace: boolean
): number | null {
	editor.chain().focus().deleteRange(range).run();
	const anchor = currentBlock(editor);
	if (!anchor) return null;
	return replace ? anchor.pos : anchor.pos + anchor.node.nodeSize;
}

export function insertAtom(editor: Editor, pos: number, node: JSONContent) {
	editor.chain().insertContentAt(pos, node).run();
	focusAfter(editor, pos, node);
}

export type BlockKind =
	| 'paragraph'
	| 'h1'
	| 'h2'
	| 'h3'
	| 'bullet'
	| 'ordered'
	| 'todo'
	| 'quote'
	| 'code'
	| 'callout'
	| 'toggle';

/** The bubble toolbar's and block menu's "turn into". */
export function turnInto(editor: Editor, kind: BlockKind) {
	const chain = editor.chain().focus();
	const inList =
		editor.isActive('bulletList') || editor.isActive('orderedList') || editor.isActive('taskList');

	switch (kind) {
		case 'paragraph': {
			if (editor.isActive('taskList')) return chain.toggleTaskList().run();
			if (editor.isActive('bulletList')) return chain.toggleBulletList().run();
			if (editor.isActive('orderedList')) return chain.toggleOrderedList().run();
			if (editor.isActive('blockquote')) return chain.toggleBlockquote().run();
			return chain.setParagraph().run();
		}
		case 'h1':
			return chain.setHeading({ level: 1 }).run();
		case 'h2':
			return chain.setHeading({ level: 2 }).run();
		case 'h3':
			return chain.setHeading({ level: 3 }).run();
		case 'bullet':
			if (inList) chain.setParagraph().run();
			return editor.chain().focus().toggleList('bulletList', 'listItem').run();
		case 'ordered':
			if (inList) chain.setParagraph().run();
			return editor.chain().focus().toggleList('orderedList', 'listItem').run();
		case 'todo':
			if (inList) chain.setParagraph().run();
			return editor.chain().focus().toggleTaskList().run();
		case 'quote':
			if (inList) chain.setParagraph().run();
			return editor.chain().focus().toggleBlockquote().run();
		case 'code':
			return editor.chain().focus().setCodeBlock().run();
		case 'callout':
		case 'toggle': {
			const block = currentBlock(editor);
			if (!block) return;
			const node: JSONContent =
				kind === 'callout'
					? {
							type: 'callout',
							attrs: { emoji: '💡' },
							content: [{ type: 'paragraph', content: block.node.content.toJSON() }]
						}
					: {
							type: 'toggle',
							attrs: { open: true },
							content: [{ type: 'paragraph', content: block.node.content.toJSON() }]
						};
			const text = block.node.textContent;
			editor
				.chain()
				.focus()
				.insertContentAt(
					{ from: block.pos, to: block.pos + block.node.nodeSize },
					node
				)
				.run();
			if (!text) {
				editor
					.chain()
					.focus()
					.setTextSelection(block.pos + 2)
					.run();
			}
			return;
		}
	}
}

/** Sets the block background token (null clears it). */
export function setBlockColor(editor: Editor, color: string | null) {
	const block = currentBlock(editor);
	if (!block) return;
	editor.view.dispatch(
		editor.view.state.tr.setNodeMarkup(block.pos, undefined, {
			...block.node.attrs,
			bg: color
		})
	);
}
