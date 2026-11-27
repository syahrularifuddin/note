import type { Editor, JSONContent } from '@tiptap/core';
import type { IconName } from '$lib/icons';
import { insertAtom, insertionPoint, placeBlock } from './block-utils';

export type SlashPage = { id: string; title: string; icon: string | null };

export type SlashContext = {
	editor: Editor;
	range: { from: number; to: number };
	replace: boolean;
	pickImage: (pos: number) => void;
	createSubpage: () => Promise<SlashPage | null>;
};

export type SlashItem = {
	id: string;
	label: string;
	hint?: string;
	keywords: string;
	icon: IconName;
	run: (context: SlashContext) => void | Promise<void>;
};

const paragraph = (): JSONContent => ({ type: 'paragraph' });
const heading = (level: 1 | 2 | 3): JSONContent => ({
	type: 'heading',
	attrs: { level }
});
const bulletList = (): JSONContent => ({
	type: 'bulletList',
	content: [{ type: 'listItem', content: [paragraph()] }]
});
const orderedList = (): JSONContent => ({
	type: 'orderedList',
	attrs: { start: 1 },
	content: [{ type: 'listItem', content: [paragraph()] }]
});
const taskList = (): JSONContent => ({
	type: 'taskList',
	content: [
		{ type: 'taskItem', attrs: { checked: false }, content: [paragraph()] }
	]
});
const toggle = (): JSONContent => ({
	type: 'toggle',
	attrs: { open: true },
	content: [paragraph()]
});
const quote = (): JSONContent => ({
	type: 'blockquote',
	content: [paragraph()]
});
const callout = (): JSONContent => ({
	type: 'callout',
	attrs: { emoji: '💡' },
	content: [paragraph()]
});
const codeBlock = (): JSONContent => ({ type: 'codeBlock', attrs: { language: null } });

function blockItem(
	id: string,
	label: string,
	keywords: string,
	icon: IconName,
	node: () => JSONContent,
	hint?: string
): SlashItem {
	return {
		id,
		label,
		keywords,
		icon,
		hint,
		run(ctx) {
			placeBlock(ctx.editor, ctx.range, node(), ctx.replace);
		}
	};
}

export const SLASH_ITEMS: SlashItem[] = [
	blockItem('text', 'Text', 'paragraph plain body', 'type', paragraph),
	blockItem('h1', 'Heading 1', 'title h1', 'heading', () => heading(1), 'H1'),
	blockItem('h2', 'Heading 2', 'subtitle h2', 'heading', () => heading(2), 'H2'),
	blockItem('h3', 'Heading 3', 'subheading h3', 'heading', () => heading(3), 'H3'),
	blockItem('bullet', 'Bulleted list', 'bullet unordered list', 'list', bulletList),
	blockItem('ordered', 'Numbered list', 'ordered number list', 'listOrdered', orderedList),
	blockItem('todo', 'To-do list', 'todo task checkbox check', 'todo', taskList),
	blockItem('toggle', 'Toggle', 'collapse fold', 'toggle', toggle),
	blockItem('quote', 'Quote', 'blockquote cite', 'quote', quote),
	blockItem('callout', 'Callout', 'callout note info warning', 'callout', callout),
	blockItem('divider', 'Divider', 'divider horizontal rule line hr', 'divider', () => ({
		type: 'horizontalRule'
	})),
	blockItem('code', 'Code block', 'code snippet pre', 'codeBlock', codeBlock),
	{
		id: 'image',
		label: 'Image',
		keywords: 'image picture photo upload png jpeg gif webp',
		icon: 'image',
		run(ctx) {
			const pos = insertionPoint(ctx.editor, ctx.range, ctx.replace);
			if (pos === null) return;
			ctx.pickImage(pos);
		}
	},
	{
		id: 'subpage',
		label: 'Sub-page',
		keywords: 'page child subpage nested link',
		icon: 'page',
		async run(ctx) {
			const pos = insertionPoint(ctx.editor, ctx.range, ctx.replace);
			if (pos === null) return;
			const page = await ctx.createSubpage();
			if (!page) return;
			insertAtom(ctx.editor, pos, {
				type: 'subpage',
				attrs: { pageId: page.id, title: page.title, icon: page.icon }
			});
		}
	}
];

export function filterSlashItems(query: string): SlashItem[] {
	const needle = query.trim().toLowerCase();
	if (!needle) return SLASH_ITEMS;
	const scored: { item: SlashItem; score: number }[] = [];
	for (const item of SLASH_ITEMS) {
		const label = item.label.toLowerCase();
		// Label matches rank above keyword matches, so "/sub" picks Sub-page
		// ahead of anything whose keywords merely contain "sub".
		const score = label.startsWith(needle)
			? 0
			: label.includes(needle)
				? 1
				: `${item.keywords} ${item.id}`.toLowerCase().includes(needle)
					? 2
					: -1;
		if (score >= 0) scored.push({ item, score });
	}
	scored.sort((a, b) => a.score - b.score);
	return scored.map((entry) => entry.item);
}
