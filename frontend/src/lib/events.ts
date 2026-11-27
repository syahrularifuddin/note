// Small app-wide notifications. Svelte stores cover state; this covers one-shot
// signals that must reach whichever page is open (e.g. a sidebar rename).
export type PageMetaEvent = { id: string; title?: string; icon?: string | null };
export type ToastKind = 'info' | 'error';
export type ToastEvent = { message: string; kind: ToastKind };

type Listener<T> = (event: T) => void;

function channel<T>() {
	const listeners = new Set<Listener<T>>();
	return {
		on(listener: Listener<T>) {
			listeners.add(listener);
			return () => listeners.delete(listener);
		},
		emit(event: T) {
			for (const listener of listeners) listener(event);
		}
	};
}

export const pageMeta = channel<PageMetaEvent>();
export const toasts = channel<ToastEvent>();

export function toast(message: string, kind: ToastKind = 'info') {
	toasts.emit({ message, kind });
}
