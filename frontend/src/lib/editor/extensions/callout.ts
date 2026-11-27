import { Node as TiptapNode, mergeAttributes } from '@tiptap/core';

export const CALLOUT_EMOJIS = [
	'💡',
	'📌',
	'✅',
	'⚠️',
	'❗',
	'🔥',
	'⭐',
	'🎯',
	'📚',
	'🧠',
	'💭',
	'📝',
	'🚀',
	'🌱',
	'🍃',
	'☕',
	'🎧',
	'🎨',
	'🔒',
	'🔑',
	'📅',
	'⏰',
	'💻',
	'🛠️',
	'🧪',
	'📈',
	'❤️',
	'🙌',
	'😂',
	'🤔',
	'👀',
	'✨',
	'🌙',
	'☀️',
	'🍀',
	'🥕'
];

export const Callout = TiptapNode.create({
	name: 'callout',
	group: 'block',
	content: 'block+',
	defining: true,

	addAttributes() {
		return {
			emoji: {
				default: '💡',
				parseHTML: (element) => element.getAttribute('data-emoji') ?? '💡',
				renderHTML: (attributes) => ({ 'data-emoji': attributes.emoji })
			}
		};
	},

	parseHTML() {
		return [{ tag: 'div[data-type="callout"]' }];
	},

	renderHTML({ HTMLAttributes }) {
		return [
			'div',
			mergeAttributes(HTMLAttributes, { 'data-type': 'callout', class: 'hs-callout' }),
			0
		];
	},

	addNodeView() {
		return ({ node, getPos }) => {
			let current = node;

			const dom = document.createElement('div');
			dom.className = 'hs-callout';
			dom.dataset.type = 'callout';

			const button = document.createElement('button');
			button.type = 'button';
			button.className = 'hs-callout-emoji';
			button.contentEditable = 'false';
			button.setAttribute('aria-label', 'Change callout icon');

			const content = document.createElement('div');
			content.className = 'hs-callout-content';

			const sync = () => {
				button.textContent = current.attrs.emoji || '💡';
			};
			sync();

			button.addEventListener('click', (event) => {
				event.preventDefault();
				event.stopPropagation();
				const pos = getPos();
				if (typeof pos !== 'number') return;
				// The picker lives in Svelte (Editor.svelte), not in this node view:
				// ProseMirror re-renders node views around interactive controls, so
				// state kept inside one is not durable.
				window.dispatchEvent(
					new CustomEvent('note-callout-emoji', {
						detail: { pos, anchor: button.getBoundingClientRect() }
					})
				);
			});

			dom.append(button, content);

			return {
				dom,
				contentDOM: content,
				update(updated) {
					if (updated.type !== current.type) return false;
					current = updated;
					sync();
					return true;
				}
			};
		};
	}
});
