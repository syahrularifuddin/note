import type { SaveState } from './types';

let saveState = $state<SaveState>('saved');
let mobileSidebar = $state(false);
let sidebarCollapsed = $state(false);
let searchOpen = $state(false);
let trashOpen = $state(false);

try {
	sidebarCollapsed = localStorage.getItem('note-sidebar-collapsed') === '1';
} catch {
	/* ignore */
}

export const chrome = {
	get saveState() {
		return saveState;
	},
	get mobileSidebar() {
		return mobileSidebar;
	},
	get sidebarCollapsed() {
		return sidebarCollapsed;
	},
	get searchOpen() {
		return searchOpen;
	},
	get trashOpen() {
		return trashOpen;
	},
	setSearchOpen(open: boolean) {
		searchOpen = open;
	},
	setTrashOpen(open: boolean) {
		trashOpen = open;
	},
	setSaveState(state: SaveState) {
		saveState = state;
	},
	setMobileSidebar(open: boolean) {
		mobileSidebar = open;
	},
	toggleSidebar() {
		sidebarCollapsed = !sidebarCollapsed;
		try {
			localStorage.setItem('note-sidebar-collapsed', sidebarCollapsed ? '1' : '0');
		} catch {
			/* ignore */
		}
	}
};
