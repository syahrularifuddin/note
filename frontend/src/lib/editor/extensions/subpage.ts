import { Node } from '@tiptap/core';

export type SubpageOptions = {
	onNavigate: (pageId: string) => void;
};

const CHEVRON = `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 6 6 6-6 6"/></svg>`;

export const Subpage = Node.create<SubpageOptions>({
	name: 'subpage',
	group: 'block',
	atom: true,
	draggable: true,
	selectable: true,

	addOptions() {
		return {
			onNavigate: () => {}
		};
	},

	addAttributes() {
		return {
			pageId: {
				default: null,
				parseHTML: (element) => element.getAttribute('data-page-id'),
				renderHTML: (attributes) => ({ 'data-page-id': attributes.pageId })
			},
			title: {
				default: '',
				parseHTML: (element) => element.getAttribute('data-title') ?? '',
				renderHTML: (attributes) => ({ 'data-title': attributes.title })
			},
			icon: {
				default: null,
				parseHTML: (element) => element.getAttribute('data-icon'),
				renderHTML: (attributes) => (attributes.icon ? { 'data-icon': attributes.icon } : {})
			}
		};
	},

	parseHTML() {
		return [{ tag: 'div[data-type="subpage"]' }];
	},

	renderHTML({ HTMLAttributes }) {
		return ['div', { ...HTMLAttributes, 'data-type': 'subpage', class: 'hs-subpage' }];
	},

	addNodeView() {
		const options = this.options;
		return ({ node }) => {
			let current = node;

			const dom = document.createElement('div');
			dom.className = 'hs-subpage';
			dom.dataset.type = 'subpage';
			dom.contentEditable = 'false';
			dom.setAttribute('role', 'link');
			dom.tabIndex = 0;

			const icon = document.createElement('span');
			icon.className = 'hs-subpage-icon';
			const title = document.createElement('span');
			title.className = 'hs-subpage-title';
			const arrow = document.createElement('span');
			arrow.className = 'hs-subpage-arrow';
			arrow.innerHTML = CHEVRON;

			const sync = () => {
				icon.textContent = current.attrs.icon || '📄';
				title.textContent = current.attrs.title || 'Untitled';
			};
			sync();

			const open = (event: Event) => {
				event.preventDefault();
				event.stopPropagation();
				if (current.attrs.pageId) options.onNavigate(String(current.attrs.pageId));
			};
			dom.addEventListener('click', open);
			dom.addEventListener('keydown', (event) => {
				if (event.key === 'Enter' || event.key === ' ') open(event);
			});

			dom.append(icon, title, arrow);

			return {
				dom,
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
