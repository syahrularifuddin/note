import { Extension } from '@tiptap/core';
import { Plugin } from '@tiptap/pm/state';
import { marked } from 'marked';

export type MarkdownPasteOptions = {
	/** Uploads an image and resolves to its URL (or null to drop it). */
	uploadImage: (file: File) => Promise<string | null>;
};

function looksLikeMarkdown(text: string) {
	const block =
		/(^|\n)\s*(#{1,6}\s|[-*+]\s|\d+\.\s|\[\s?\]\s|>\s|```|(---|\*\*\*|___)\s*$)/;
	const inline = /(\*\*[^*\n]+\*\*|__[^_\n]+__|~~[^~\n]+~~|`[^`\n]+`|\[[^\]\n]+\]\([^)\n]+\))/;
	return block.test(text) || inline.test(text);
}

export const MarkdownPaste = Extension.create<MarkdownPasteOptions>({
	name: 'markdownPaste',

	addOptions() {
		return {
			uploadImage: async () => null
		};
	},

	addProseMirrorPlugins() {
		const editor = this.editor;
		const upload = this.options.uploadImage;

		const insertImages = (files: File[], pos: number) => {
			void (async () => {
				let at = pos;
				for (const file of files) {
					const url = await upload(file);
					if (!url) continue;
					editor
						.chain()
						.insertContentAt(at, {
							type: 'image',
							attrs: { src: url, alt: file.name }
						})
						.run();
					at += 1;
				}
			})();
		};

		return [
			new Plugin({
				props: {
					handlePaste(view, event) {
						const data = event.clipboardData;
						if (!data) return false;

						const files = Array.from(data.files ?? []).filter((file) =>
							file.type.startsWith('image/')
						);
						if (files.length) {
							insertImages(files, view.state.selection.from);
							return true;
						}

						// Rich HTML goes through ProseMirror's own parser; markdown
						// from plain-text sources is converted to real blocks.
						if (data.types.includes('text/html')) return false;
						const text = data.getData('text/plain');
						if (!text || !looksLikeMarkdown(text)) return false;
						const html = marked.parse(text, { async: false, gfm: true, breaks: false });
						editor.chain().focus().insertContent(html).run();
						return true;
					},

					handleDrop(view, event) {
						// A drag that started inside the editor (e.g. an image block) is a
						// move: ProseMirror handles it. Chrome also attaches a dragged
						// <img> as a File, which would otherwise upload a copy.
						if (view.dragging) return false;
						const dragged = event.dataTransfer;
						if (!dragged) return false;
						const files = Array.from(dragged.files ?? []).filter((file) =>
							file.type.startsWith('image/')
						);
						if (!files.length) return false;
						event.preventDefault();
						const coords = view.posAtCoords({
							left: event.clientX,
							top: event.clientY
						});
						insertImages(files, coords?.pos ?? view.state.selection.from);
						return true;
					}
				}
			})
		];
	}
});
