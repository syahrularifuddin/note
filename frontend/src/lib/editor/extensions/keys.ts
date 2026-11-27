import { Extension } from '@tiptap/core';

export type EditingKeysOptions = {
	onSearch: () => void;
	onLink: () => void;
	onExitTitle: () => void;
};

function listItemTypeAt(editor: import('@tiptap/core').Editor): 'listItem' | 'taskItem' | null {
	const { $from } = editor.state.selection;
	for (let depth = $from.depth; depth > 0; depth--) {
		const name = $from.node(depth).type.name;
		if (name === 'listItem' || name === 'taskItem') return name;
	}
	return null;
}

// Enter/Backspace/Tab behaviour that Tiptap does not ship by default, matched to
// what Notion does on the same keys.
export const EditingKeys = Extension.create<EditingKeysOptions>({
	name: 'editingKeys',

	addOptions() {
		return {
			onSearch: () => {},
			onLink: () => {},
			onExitTitle: () => {}
		};
	},

	addKeyboardShortcuts() {
		return {
			'Mod-k': () => {
				const { selection } = this.editor.state;
				if (!selection.empty) this.options.onLink();
				else this.options.onSearch();
				return true;
			},

			ArrowUp: () => {
				const { selection } = this.editor.state;
				if (!selection.empty) return false;
				const { $from } = selection;
				if ($from.parentOffset !== 0) return false;
				// Only when this is the very first block of the document.
				if ($from.depth !== 1 || $from.before(1) !== 0) return false;
				this.options.onExitTitle();
				return true;
			},

			Enter: () => {
				const { selection } = this.editor.state;
				if (!selection.empty) return false;
				const { $from } = selection;
				for (let depth = $from.depth; depth > 0; depth--) {
					const node = $from.node(depth);
					if (node.type.name !== 'listItem' && node.type.name !== 'taskItem') continue;
					// Notion: Enter on an empty item outdents it, then leaves the list.
					if (node.textContent.trim() !== '' || node.childCount > 1) return false;
					const lifted = this.editor.commands.liftListItem(node.type.name);
					if (lifted) return true;
					// Already at the outermost level: turn the empty item into text.
					return this.editor.commands.setParagraph();
				}
				return false;
			},

			Backspace: () => {
				const { selection } = this.editor.state;
				if (!selection.empty) return false;
				const { $from } = selection;
				if ($from.parentOffset !== 0) return false;
				if ($from.parent.type.name === 'heading') {
					return this.editor.chain().focus().setParagraph().run();
				}
				if ($from.parent.type.name === 'paragraph') {
					for (let depth = $from.depth; depth > 0; depth--) {
						if ($from.node(depth).type.name === 'blockquote') {
							return this.editor.chain().focus().toggleBlockquote().run();
						}
					}
				}
				return false;
			},

			'Mod-Enter': () => {
				if (!this.editor.isActive('codeBlock')) return false;
				return this.editor.commands.exitCode();
			},

			Tab: () => {
				if (this.editor.isActive('codeBlock')) {
					this.editor.commands.insertContent('  ');
					return true;
				}
				const type = listItemTypeAt(this.editor);
				if (type) {
					// Consume Tab even when there is no previous item to nest under,
					// so the browser does not move focus out of the editor.
					this.editor.commands.sinkListItem(type);
					return true;
				}
				return false;
			},

			'Shift-Tab': () => {
				const type = listItemTypeAt(this.editor);
				if (!type) return false;
				this.editor.commands.liftListItem(type);
				return true;
			}
		};
	}
});
