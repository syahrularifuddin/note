import { api } from './api';
import type { PageKind, PageSummary, Workspace } from './types';

const EXPANDED_KEY = 'note-expanded';
const WORKSPACE_KEY = 'note-workspace';

function loadExpanded(): Set<string> {
	try {
		const raw = localStorage.getItem(EXPANDED_KEY);
		const parsed = raw ? JSON.parse(raw) : [];
		return new Set(Array.isArray(parsed) ? parsed.filter((id) => typeof id === 'string') : []);
	} catch {
		return new Set();
	}
}

let workspaces = $state<Workspace[]>([]);
let workspaceId = $state(readWorkspace());
let pages = $state<PageSummary[]>([]);
let expanded = $state<Set<string>>(new Set());
let loaded = $state(false);
let loading = $state(false);
let error = $state<string | null>(null);

function readWorkspace(): string {
	try {
		return localStorage.getItem(WORKSPACE_KEY) || 'default';
	} catch {
		return 'default';
	}
}

function persistExpanded() {
	try {
		localStorage.setItem(EXPANDED_KEY, JSON.stringify([...expanded]));
	} catch {
		/* private mode */
	}
}

export const tree = {
	get workspaces() {
		return workspaces;
	},
	get workspaceId() {
		return workspaceId;
	},
	get workspace(): Workspace | undefined {
		return workspaces.find((entry) => entry.id === workspaceId);
	},
	/** Switches the sidebar to another workspace and reloads its pages. */
	async selectWorkspace(id: string) {
		if (id === workspaceId && loaded) return;
		workspaceId = id;
		try {
			localStorage.setItem(WORKSPACE_KEY, id);
		} catch {
			/* private mode */
		}
		pages = [];
		loaded = false;
		await this.refresh();
	},
	async createWorkspace(name: string) {
		const created = await api.createWorkspace(name);
		workspaces = [...workspaces, created];
		await this.selectWorkspace(created.id);
		return created;
	},
	async renameWorkspace(id: string, name: string) {
		await api.renameWorkspace(id, name);
		workspaces = workspaces.map((entry) => (entry.id === id ? { ...entry, name } : entry));
	},
	async deleteWorkspace(id: string) {
		await api.deleteWorkspace(id);
		workspaces = workspaces.filter((entry) => entry.id !== id);
		if (id === workspaceId && workspaces[0]) await this.selectWorkspace(workspaces[0].id);
	},
	get pages() {
		return pages;
	},
	get loaded() {
		return loaded;
	},
	get loading() {
		return loading;
	},
	get error() {
		return error;
	},
	children(parentId: string | null): PageSummary[] {
		return pages.filter((page) => page.parent_id === parentId);
	},
	byId(id: string): PageSummary | undefined {
		return pages.find((page) => page.id === id);
	},
	/** Root → immediate parent. */
	ancestors(id: string): PageSummary[] {
		const chain: PageSummary[] = [];
		let current = this.byId(id);
		let guard = 0;
		while (current?.parent_id && guard++ < 100) {
			const parent = this.byId(current.parent_id);
			if (!parent) break;
			chain.unshift(parent);
			current = parent;
		}
		return chain;
	},
	isExpanded(id: string) {
		return expanded.has(id);
	},
	hasChildren(id: string) {
		return pages.some((page) => page.parent_id === id);
	},
	toggle(id: string) {
		const next = new Set(expanded);
		if (next.has(id)) next.delete(id);
		else next.add(id);
		expanded = next;
		persistExpanded();
	},
	expand(id: string) {
		if (expanded.has(id)) return;
		const next = new Set(expanded);
		next.add(id);
		expanded = next;
		persistExpanded();
	},
	expandAncestors(id: string) {
		let next: Set<string> | null = null;
		for (const ancestor of this.ancestors(id)) {
			if (expanded.has(ancestor.id)) continue;
			next ??= new Set(expanded);
			next.add(ancestor.id);
		}
		if (!next) return;
		expanded = next;
		persistExpanded();
	},
	async refresh() {
		loading = true;
		let requested = workspaceId;
		try {
			const known = () => workspaces.some((entry) => entry.id === workspaceId);
			// Refetch when the cached list lacks the selection: it may have been
			// created in another tab.
			if (!known()) workspaces = await api.listWorkspaces();
			// Still missing: it was deleted, so fall back to the first one.
			if (!known() && workspaces[0]) {
				workspaceId = workspaces[0].id;
				try {
					localStorage.setItem(WORKSPACE_KEY, workspaceId);
				} catch {
					/* private mode */
				}
			}
			requested = workspaceId;
			const result = await api.listPages(requested);
			// A switch while this was in flight: the newer refresh owns `pages`.
			if (requested !== workspaceId) return;
			pages = result;
			error = null;
			loaded = true;
		} catch (err) {
			if (requested === workspaceId) {
				error = err instanceof Error ? err.message : 'Could not load pages';
			}
		} finally {
			// A stale refresh must not hide the spinner of the newer one.
			if (requested === workspaceId) loading = false;
		}
	},
	async create(parentId: string | null, title = '', kind: PageKind = 'doc') {
		const page = await api.createPage({
			parent_id: parentId,
			workspace_id: workspaceId,
			title,
			kind
		});
		if (parentId) this.expand(parentId);
		await this.refresh();
		return page;
	},
	/** Creates a markdown page holding `text` (the "Import .md" path). */
	async importMarkdown(parentId: string | null, title: string, text: string) {
		const page = await api.createPage({
			parent_id: parentId,
			workspace_id: workspaceId,
			title,
			kind: 'markdown'
		});
		let saved: { version: number; updated_at: number };
		try {
			saved = await api.patchPage(page.id, {
				version: page.version,
				content: { type: 'markdown', text }
			});
		} catch (err) {
			// Don't leave an empty page behind; the file is still on disk to retry.
			await api.deleteForever(page.id).catch(() => {});
			throw err;
		}
		if (parentId) this.expand(parentId);
		await this.refresh();
		// The patch bumped the version: return what the server now holds.
		return { ...page, ...saved, content: { type: 'markdown' as const, text } };
	},
	async rename(id: string, title: string) {
		// Title-only patches do not touch `version`: they cannot clobber a body.
		await api.patchPage(id, { force: true, title });
		pages = pages.map((page) => (page.id === id ? { ...page, title } : page));
	},
	async setIcon(id: string, icon: string | null) {
		await api.patchPage(id, { force: true, icon });
		pages = pages.map((page) => (page.id === id ? { ...page, icon } : page));
	},
	patchLocal(id: string, patch: { title?: string; icon?: string | null }) {
		pages = pages.map((page) => (page.id === id ? { ...page, ...patch } : page));
	},
	async trash(id: string) {
		await api.trashPage(id);
		const next = new Set(expanded);
		next.delete(id);
		expanded = next;
		persistExpanded();
		await this.refresh();
	},
	async duplicate(id: string) {
		const original = await api.getPage(id);
		const copy = await api.createPage({
			parent_id: original.parent_id,
			workspace_id: original.workspace_id,
			title: original.title ? `${original.title} (copy)` : '',
			kind: original.content.type === 'markdown' ? 'markdown' : 'doc'
		});
		try {
			await api.patchPage(copy.id, {
				version: copy.version,
				content: original.content,
				icon: original.icon
			});
		} catch (err) {
			// Don't leave an empty copy behind.
			await api.deleteForever(copy.id).catch(() => {});
			throw err;
		}
		await this.refresh();
		return copy;
	},
	async move(id: string, parentId: string | null, afterId: string | null) {
		await api.movePage(id, { parent_id: parentId, after_id: afterId });
		await this.refresh();
	},
	/** Moves a page and its subtree to the top level of another workspace. */
	async moveToWorkspace(id: string, targetId: string) {
		await api.movePage(id, { parent_id: null, workspace_id: targetId });
		await this.refresh();
	},
	async restore(id: string) {
		const page = await api.restorePage(id);
		await this.refresh();
		return page;
	},
	async deleteForever(id: string) {
		await api.deleteForever(id);
		await this.refresh();
	}
};
