import { Node, mergeAttributes } from '@tiptap/core';

const ARROW = `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 6 6 6-6 6"/></svg>`;

export const Toggle = Node.create({
	name: 'toggle',
	group: 'block',
	content: 'block+',
	defining: true,
	isolating: false,

	addAttributes() {
		return {
			open: {
				default: true,
				parseHTML: (element) => element.getAttribute('data-open') !== 'false',
				renderHTML: (attributes) => ({ 'data-open': String(attributes.open !== false) })
			}
		};
	},

	parseHTML() {
		return [{ tag: 'div[data-type="toggle"]' }];
	},

	renderHTML({ HTMLAttributes }) {
		return [
			'div',
			mergeAttributes(HTMLAttributes, { 'data-type': 'toggle', class: 'hs-toggle' }),
			0
		];
	},

	addNodeView() {
		return ({ node, editor, getPos }) => {
			let current = node;

			const dom = document.createElement('div');
			dom.className = 'hs-toggle';
			dom.dataset.type = 'toggle';

			const button = document.createElement('button');
			button.type = 'button';
			button.className = 'hs-toggle-btn';
			button.contentEditable = 'false';
			button.innerHTML = ARROW;

			const content = document.createElement('div');
			content.className = 'hs-toggle-content';

			const sync = () => {
				const open = current.attrs.open !== false;
				dom.dataset.open = String(open);
				button.setAttribute('aria-expanded', String(open));
				button.setAttribute('aria-label', open ? 'Collapse toggle' : 'Expand toggle');
			};
			sync();

			button.addEventListener('click', (event) => {
				event.preventDefault();
				event.stopPropagation();
				const pos = getPos();
				if (typeof pos !== 'number') return;
				const next = { ...current.attrs, open: current.attrs.open === false };
				editor.view.dispatch(editor.view.state.tr.setNodeMarkup(pos, undefined, next));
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
