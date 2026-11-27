import { Mark, mergeAttributes } from '@tiptap/core';

export const COLOR_TOKENS = ['brand', 'teal', 'lilac', 'rose', 'muted'] as const;
export type ColorToken = (typeof COLOR_TOKENS)[number];

// Inline colour marks store a token name, not a hex value, so the same document
// works in both themes. The CSS lives in app.css (.hs-tc-* / .hs-bg-*).
export const TextColor = Mark.create({
	name: 'textColor',
	addAttributes() {
		return {
			color: {
				default: null,
				parseHTML: (element) => element.getAttribute('data-tc'),
				renderHTML: (attributes) =>
					attributes.color ? { 'data-tc': attributes.color } : {}
			}
		};
	},
	parseHTML() {
		return [{ tag: 'span[data-tc]' }];
	},
	renderHTML({ HTMLAttributes }) {
		const color = HTMLAttributes['data-tc'] as string | undefined;
		return [
			'span',
			mergeAttributes(HTMLAttributes, color ? { class: `hs-tc-${color}` } : {}),
			0
		];
	}
});

export const BgColor = Mark.create({
	name: 'bgColor',
	addAttributes() {
		return {
			color: {
				default: null,
				parseHTML: (element) => element.getAttribute('data-bg'),
				renderHTML: (attributes) =>
					attributes.color ? { 'data-bg': attributes.color } : {}
			}
		};
	},
	parseHTML() {
		return [{ tag: 'span[data-bg]' }];
	},
	renderHTML({ HTMLAttributes }) {
		const color = HTMLAttributes['data-bg'] as string | undefined;
		return [
			'span',
			mergeAttributes(HTMLAttributes, color ? { class: `hs-bg-${color}` } : {}),
			0
		];
	}
});
