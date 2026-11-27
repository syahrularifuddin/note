import type { JSONContent } from '@tiptap/core';

export type EditorApi = {
	focus: () => void;
	focusStart: () => void;
	setContent: (content: JSONContent) => void;
	syncSubpages: (meta: Map<string, { title: string; icon: string | null }>) => void;
};
