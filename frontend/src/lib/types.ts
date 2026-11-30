export type PageSummary = {
	id: string;
	parent_id: string | null;
	title: string;
	icon: string | null;
	position: string;
	updated_at: number;
	kind: PageKind;
	workspace_id: string;
};

export type Workspace = {
	id: string;
	name: string;
	created_at: number;
};

export type PageKind = 'doc' | 'markdown';

export type MarkdownDoc = {
	type: 'markdown';
	text: string;
};

export type TiptapDoc = {
	type: 'doc';
	content?: unknown[];
};

export type PageData = {
	id: string;
	parent_id: string | null;
	title: string;
	icon: string | null;
	content: TiptapDoc | MarkdownDoc;
	position: string;
	version: number;
	created_at: number;
	updated_at: number;
	workspace_id: string;
};

export type TrashItem = {
	id: string;
	parent_id: string | null;
	title: string;
	icon: string | null;
	deleted_at: number;
	kind: PageKind;
};

export type SearchHit = {
	id: string;
	title: string;
	icon: string | null;
	updated_at: number;
	snippet: string | null;
	kind: PageKind;
};

export type UploadResult = {
	id: string;
	url: string;
	mime: string;
	size: number;
};

export type SaveState = 'saved' | 'saving' | 'dirty' | 'offline' | 'conflict';
