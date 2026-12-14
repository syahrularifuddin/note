import type {
	PageData,
	PageKind,
	PageSummary,
	SearchHit,
	TrashItem,
	UploadResult,
	Workspace
} from './types';

export class ApiError extends Error {
	status: number;
	body: Record<string, unknown> | null;

	constructor(status: number, body: Record<string, unknown> | null) {
		super(
			typeof body?.message === 'string' ? body.message : `Request failed (${status})`
		);
		this.name = 'ApiError';
		this.status = status;
		this.body = body;
	}

	get code(): string | undefined {
		return typeof this.body?.error === 'string' ? this.body.error : undefined;
	}
}

type UnauthorizedHandler = () => void;
let onUnauthorized: UnauthorizedHandler | null = null;
export function setUnauthorizedHandler(handler: UnauthorizedHandler) {
	onUnauthorized = handler;
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
	let response: Response;
	try {
		response = await fetch(path, {
			credentials: 'include',
			...init,
			headers: {
				...(init.body && !(init.body instanceof FormData)
					? { 'content-type': 'application/json' }
					: {}),
				...init.headers
			}
		});
	} catch (err) {
		throw new ApiError(0, { error: 'offline', message: 'Network unreachable.' });
	}

	if (response.status === 401) {
		onUnauthorized?.();
	}
	if (!response.ok) {
		let body: Record<string, unknown> | null = null;
		try {
			body = await response.json();
		} catch {
			/* not JSON */
		}
		throw new ApiError(response.status, body);
	}
	if (response.status === 204) return undefined as T;
	return (await response.json()) as T;
}

export const api = {
	async logout() {
		await request<unknown>('/api/auth/logout', { method: 'POST' });
	},
	me() {
		return request<{ authenticated: boolean }>('/api/auth/me');
	},
	listWorkspaces() {
		return request<Workspace[]>('/api/workspaces');
	},
	createWorkspace(name: string) {
		return request<Workspace>('/api/workspaces', {
			method: 'POST',
			body: JSON.stringify({ name })
		});
	},
	renameWorkspace(id: string, name: string) {
		return request<void>(`/api/workspaces/${encodeURIComponent(id)}`, {
			method: 'PATCH',
			body: JSON.stringify({ name })
		});
	},
	deleteWorkspace(id: string) {
		return request<void>(`/api/workspaces/${encodeURIComponent(id)}`, { method: 'DELETE' });
	},
	listPages(workspace: string) {
		return request<PageSummary[]>(`/api/pages?workspace=${encodeURIComponent(workspace)}`);
	},
	getPage(id: string) {
		return request<PageData>(`/api/pages/${encodeURIComponent(id)}`);
	},
	createPage(input: {
		parent_id?: string | null;
		workspace_id?: string;
		after_id?: string | null;
		title?: string;
		kind?: PageKind;
	}) {
		return request<PageData>('/api/pages', {
			method: 'POST',
			body: JSON.stringify(input)
		});
	},
	patchPage(
		id: string,
		input: {
			version?: number;
			force?: boolean;
			title?: string;
			icon?: string | null;
			content?: unknown;
		}
	) {
		return request<{ id: string; version: number; updated_at: number }>(
			`/api/pages/${encodeURIComponent(id)}`,
			{ method: 'PATCH', body: JSON.stringify(input) }
		);
	},
	movePage(
		id: string,
		input: { parent_id: string | null; after_id?: string | null; workspace_id?: string }
	) {
		return request<PageSummary>(`/api/pages/${encodeURIComponent(id)}/move`, {
			method: 'POST',
			body: JSON.stringify(input)
		});
	},
	trashPage(id: string) {
		return request<void>(`/api/pages/${encodeURIComponent(id)}`, { method: 'DELETE' });
	},
	listTrash(workspace: string) {
		return request<TrashItem[]>(`/api/trash?workspace=${encodeURIComponent(workspace)}`);
	},
	restorePage(id: string) {
		return request<PageData>(`/api/pages/${encodeURIComponent(id)}/restore`, {
			method: 'POST'
		});
	},
	deleteForever(id: string) {
		return request<void>(`/api/pages/${encodeURIComponent(id)}/permanent`, {
			method: 'DELETE'
		});
	},
	search(query: string, workspace: string) {
		return request<SearchHit[]>(
			`/api/search?q=${encodeURIComponent(query)}&workspace=${encodeURIComponent(workspace)}`
		);
	},
	createSecret(ciphertext: string, ttl_secs: number, auth?: string) {
		return request<{ id: string; expires_at: number }>('/api/secrets', {
			method: 'POST',
			body: JSON.stringify({ ciphertext, ttl_secs, auth })
		});
	},
	revealSecret(id: string, auth?: string) {
		return request<{ ciphertext: string }>(`/api/secrets/${encodeURIComponent(id)}/reveal`, {
			method: 'POST',
			body: JSON.stringify({ auth })
		});
	},
	async upload(file: File) {
		const form = new FormData();
		form.append('file', file);
		return request<UploadResult>('/api/uploads', { method: 'POST', body: form });
	}
};
