import { api } from './api';
import type { PageKind, PageSummary } from './types';

const EXPANDED_KEY = 'note-expanded';

function loadExpanded(): Set<string> {
	try {
		const raw = localStorage.getItem(EXPANDED_KEY);
		const parsed = raw ? JSON.parse(raw) : [];
		return new Set(Array.isArray(parsed) ? parsed.filter((id) => typeof id === 'string') : []);
	} catch {
		return new Set();
	}
}

let pages = $state<PageSummary[]>([]);
let expanded = $state<Set<string>>(new Set());
let loaded = $state(false);
let loading = $state(false);
let error = $state<string | null>(null);

function persistExpanded() {
	try {
		localStorage.setItem(EXPANDED_KEY, JSON.stringify([...expanded]));
	} catch {
		/* private mode */
	}
}

export const tree = {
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
		try {
			pages = await api.listPages();
			error = null;
			loaded = true;
		} catch (err) {
			error = err instanceof Error ? err.message : 'Could not load pages';
		} finally {
			loading = false;
		}
	},
	async create(parentId: string | null, title = '', kind: PageKind = 'doc') {
		const page = await api.createPage({ parent_id: parentId, title, kind });
		if (parentId) this.expand(parentId);
		await this.refresh();
		return page;
	},
	/** Creates a markdown page holding `text` (the "Import .md" path). */
	async importMarkdown(parentId: string | null, title: string, text: string) {
		const page = await api.createPage({ parent_id: parentId, title, kind: 'markdown' });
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
