import { Extension } from '@tiptap/core';

// Block-level background (the block menu's "Colour"). Global attributes keep it
// working on paragraphs, headings, quotes and lists without a bespoke node per
// block. The value is a design token, rendered as a class in both themes.
export const BlockColor = Extension.create({
	name: 'blockColor',
	addGlobalAttributes() {
		return [
			{
				types: [
					'paragraph',
					'heading',
					'blockquote',
					'codeBlock',
					'bulletList',
					'orderedList',
					'taskList'
				],
				attributes: {
					bg: {
						default: null,
						parseHTML: (element) => element.getAttribute('data-block-bg'),
						renderHTML: (attributes) =>
							attributes.bg
								? { 'data-block-bg': attributes.bg, class: `hs-bg-${attributes.bg}` }
								: {}
					}
				}
			}
		];
	}
});
