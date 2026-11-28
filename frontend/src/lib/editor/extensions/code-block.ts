import CodeBlockLowlight from '@tiptap/extension-code-block-lowlight';
import { common, createLowlight } from 'lowlight';

export const lowlight = createLowlight(common);

const COPY = `<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V4H4v12h4"/></svg>`;

const FRIENDLY: Record<string, string> = {
	typescript: 'TypeScript',
	javascript: 'JavaScript',
	jsx: 'JSX',
	tsx: 'TSX',
	bash: 'Shell',
	shell: 'Shell',
	json: 'JSON',
	markdown: 'Markdown',
	python: 'Python',
	rust: 'Rust',
	html: 'HTML',
	css: 'CSS',
	sql: 'SQL',
	yaml: 'YAML',
	plaintext: 'Plain text'
};

export const CodeBlock = CodeBlockLowlight.extend({
	addNodeView() {
		return ({ node, editor, getPos }) => {
			let current = node;
			const languages = lowlight.listLanguages().sort();

			const dom = document.createElement('div');
			dom.className = 'hs-code';

			const header = document.createElement('div');
			header.className = 'hs-code-header';
			header.contentEditable = 'false';

			const select = document.createElement('select');
			select.className = 'hs-code-lang';
			select.setAttribute('aria-label', 'Code language');
			const plain = document.createElement('option');
			plain.value = '';
			plain.textContent = 'Plain text';
			select.append(plain);
			for (const language of languages) {
				const option = document.createElement('option');
				option.value = language;
				option.textContent = FRIENDLY[language] ?? language;
				select.append(option);
			}
			select.addEventListener('change', () => {
				const pos = getPos();
				if (typeof pos !== 'number') return;
				editor.view.dispatch(
					editor.view.state.tr.setNodeMarkup(pos, undefined, {
						...current.attrs,
						language: select.value || null
					})
				);
			});

			const copy = document.createElement('button');
			copy.type = 'button';
			copy.className = 'hs-code-copy';
			copy.innerHTML = `${COPY}<span>Copy</span>`;
			copy.addEventListener('click', (event) => {
				event.preventDefault();
				void navigator.clipboard?.writeText(current.textContent).then(() => {
					copy.querySelector('span')!.textContent = 'Copied';
					setTimeout(() => {
						copy.querySelector('span')!.textContent = 'Copy';
					}, 1500);
				});
			});

			header.append(select, copy);

			const pre = document.createElement('pre');
			const code = document.createElement('code');
			pre.append(code);
			dom.append(header, pre);

			const sync = () => {
				const language = (current.attrs.language as string | null) ?? '';
				select.value = languages.includes(language) ? language : '';
			};
			sync();

			return {
				dom,
				contentDOM: code,
				// the header is our own UI: keep ProseMirror from eating its clicks
				// (closing the select) or re-rendering when "Copied" changes its text
				stopEvent: (event) => header.contains(event.target as Node),
				ignoreMutation: (mutation) =>
					mutation.type !== 'selection' && !code.contains(mutation.target),
				update(updated) {
					if (updated.type !== current.type) return false;
					current = updated;
					sync();
					return true;
				}
			};
		};
	}
}).configure({ lowlight, defaultLanguage: null });
