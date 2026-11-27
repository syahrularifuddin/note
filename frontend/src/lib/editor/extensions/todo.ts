import { Extension, InputRule } from '@tiptap/core';
import { TextSelection } from '@tiptap/pm/state';

// TaskItem ships the `[ ] ` shortcut; the spec (and Notion) also accept `[] `.
export const TodoShortcut = Extension.create({
	name: 'todoShortcut',
	addInputRules() {
		return [
			new InputRule({
				find: /^\s*\[\]\s$/,
				handler: ({ state, range }) => {
					const schema = state.schema;
					const paragraph = schema.nodes.paragraph;
					const taskList = schema.nodes.taskList;
					const taskItem = schema.nodes.taskItem;
					if (!paragraph || !taskList || !taskItem) return;

					const $from = state.doc.resolve(range.from);
					let depth = $from.depth;
					while (depth > 0 && !$from.node(depth).isTextblock) depth--;
					if (depth <= 0) return;
					const start = $from.before(depth);
					const end = $from.after(depth);
					const node = taskList.create(
						null,
						taskItem.create({ checked: false }, paragraph.create())
					);
					state.tr.replaceWith(start, end, node);
					const target = Math.min(start + 3, state.tr.doc.content.size);
					state.tr.setSelection(TextSelection.create(state.tr.doc, target));
				}
			})
		];
	}
});
