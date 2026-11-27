import type { JSONContent } from '@tiptap/core';
import { api, ApiError } from '$lib/api';
import { toast } from '$lib/events';
import type { PageData, SaveState } from '$lib/types';

const DRAFT_PREFIX = 'note-draft:';
const SAVE_DELAY = 800;

export type Draft = {
	title: string;
	icon: string | null;
	content: JSONContent;
	version: number;
	savedAt: number;
};

function draftKey(pageId: string) {
	return `${DRAFT_PREFIX}${pageId}`;
}

export function readDraft(pageId: string): Draft | null {
	try {
		const raw = localStorage.getItem(draftKey(pageId));
		if (!raw) return null;
		const parsed = JSON.parse(raw) as Draft;
		if (typeof parsed?.version !== 'number' || !parsed.content) return null;
		return parsed;
	} catch {
		return null;
	}
}

function writeDraft(pageId: string, draft: Draft) {
	try {
		localStorage.setItem(draftKey(pageId), JSON.stringify(draft));
	} catch {
		/* storage full or private mode */
	}
}

function clearDraft(pageId: string) {
	try {
		localStorage.removeItem(draftKey(pageId));
	} catch {
		/* ignore */
	}
}

/**
 * Owns autosave, retries, conflict detection and the local draft fallback.
 * Losing typed text is the worst bug this app can have, so every failure path
 * leaves the text either in the editor or in localStorage.
 */
export class PageSaver {
	state = $state<SaveState>('saved');
	conflictVersion = $state<number | null>(null);
	draftAvailable = $state<Draft | null>(null);
	version = $state(1);

	private pageId: string;
	private title: string;
	private icon: string | null;
	private content: JSONContent;
	private timer: ReturnType<typeof setTimeout> | null = null;
	private retryDelay = 1000;
	private inFlight: Promise<void> | null = null;
	private disposed = false;
	private draftTimer: ReturnType<typeof setTimeout> | null = null;
	private revision = 0;

	constructor(page: PageData) {
		this.pageId = page.id;
		this.title = page.title;
		this.icon = page.icon;
		this.content = page.content as JSONContent;
		this.version = page.version;

		const draft = readDraft(page.id);
		if (
			draft &&
			draft.version >= page.version &&
			(draft.title !== page.title ||
				JSON.stringify(draft.content) !== JSON.stringify(page.content))
		) {
			this.draftAvailable = draft;
		} else if (draft) {
			clearDraft(page.id);
		}
	}

	get pending() {
		return this.state === 'dirty' || this.state === 'saving' || this.state === 'offline';
	}

	updateTitle(title: string) {
		this.title = title;
		this.touch();
	}

	updateIcon(icon: string | null) {
		this.icon = icon;
		this.touch();
	}

	updateContent(content: JSONContent) {
		this.content = content;
		this.touch();
	}

	private touch() {
		if (this.disposed) return;
		this.revision += 1;
		this.queueDraft();
		if (this.state === 'conflict') return;
		this.state = 'dirty';
		this.schedule(SAVE_DELAY);
	}

	/** localStorage writes are synchronous; don't stringify the doc on every key. */
	private queueDraft() {
		if (this.draftTimer) return;
		this.draftTimer = setTimeout(() => {
			this.draftTimer = null;
			this.persistDraft();
		}, 400);
	}

	private persistDraft() {
		writeDraft(this.pageId, {
			title: this.title,
			icon: this.icon,
			content: this.content,
			version: this.version,
			savedAt: Date.now()
		});
	}

	private schedule(delay: number) {
		if (this.timer) clearTimeout(this.timer);
		this.timer = setTimeout(() => {
			this.timer = null;
			void this.save();
		}, delay);
	}

	async save(force = false): Promise<void> {
		if (this.disposed) return;
		if (this.timer) {
			clearTimeout(this.timer);
			this.timer = null;
		}
		if (this.conflictVersion !== null && !force) return;
		if (this.inFlight) {
			await this.inFlight;
			if (this.state === 'saved' && !force) return;
		}

		const revision = this.revision;
		const snapshot = {
			title: this.title,
			icon: this.icon,
			content: this.content,
			version: this.version
		};
		this.state = 'saving';

		const task = (async () => {
			try {
				const result = await api.patchPage(this.pageId, {
					version: snapshot.version,
					force,
					title: snapshot.title,
					icon: snapshot.icon,
					content: snapshot.content
				});
				this.version = result.version;
				this.conflictVersion = null;
				this.retryDelay = 1000;
				if (this.revision === revision) {
					this.state = 'saved';
					clearDraft(this.pageId);
					this.draftAvailable = null;
				} else {
					// More text arrived while this request was in flight: keep the
					// draft until that later content is on the server too.
					this.state = 'dirty';
					this.schedule(SAVE_DELAY);
				}
			} catch (err) {
				if (err instanceof ApiError && err.status === 409) {
					const current = Number(err.body?.current_version);
					this.conflictVersion = Number.isFinite(current) ? current : null;
					this.state = 'conflict';
					this.persistDraft();
				} else if (err instanceof ApiError && (err.status === 0 || err.status >= 500)) {
					this.state = 'offline';
					this.persistDraft();
					const delay = this.retryDelay;
					this.retryDelay = Math.min(this.retryDelay * 2, 30000);
					this.schedule(delay);
				} else if (err instanceof ApiError && err.status === 401) {
					this.state = 'dirty';
					this.persistDraft();
				} else {
					this.state = 'dirty';
					this.persistDraft();
					toast(err instanceof Error ? err.message : 'Could not save', 'error');
				}
			} finally {
				this.inFlight = null;
			}
		})();

		this.inFlight = task;
		await task;
	}

	async flush(): Promise<void> {
		if (this.conflictVersion !== null) return;
		if (this.timer) {
			clearTimeout(this.timer);
			this.timer = null;
		}
		if (this.state === 'saved') return;
		await this.save();
	}

	async overwrite(): Promise<void> {
		await this.save(true);
	}

	/** Replace local state with a fresh server copy (the "reload" path). */
	reload(page: PageData) {
		this.title = page.title;
		this.icon = page.icon;
		this.content = page.content as JSONContent;
		this.version = page.version;
		this.conflictVersion = null;
		this.state = 'saved';
		this.draftAvailable = null;
		clearDraft(this.pageId);
	}

	/** Adopt the locally stored draft and schedule a save. */
	applyDraft(draft: Draft) {
		this.title = draft.title;
		this.icon = draft.icon;
		this.content = draft.content;
		this.draftAvailable = null;
		if (this.timer) clearTimeout(this.timer);
		this.state = 'dirty';
		this.persistDraft();
		this.schedule(SAVE_DELAY);
	}

	discardDraft() {
		this.draftAvailable = null;
		clearDraft(this.pageId);
	}

	dispose() {
		this.disposed = true;
		if (this.timer) clearTimeout(this.timer);
		if (this.draftTimer) clearTimeout(this.draftTimer);
	}
}
