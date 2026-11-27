export type ThemeChoice = 'system' | 'light' | 'dark';

const KEY = 'note-theme';

function systemPrefersDark() {
	return typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches;
}

function apply(choice: ThemeChoice) {
	if (typeof document === 'undefined') return;
	const dark = choice === 'dark' || (choice === 'system' && systemPrefersDark());
	document.documentElement.setAttribute('data-theme', dark ? 'halo-dark' : 'halo-light');
}

let choice = $state<ThemeChoice>('system');
let dark = $state(false);

export const theme = {
	get choice() {
		return choice;
	},
	get dark() {
		return dark;
	},
	init() {
		const stored = localStorage.getItem(KEY);
		choice = stored === 'light' || stored === 'dark' ? stored : 'system';
		this.applyChoice(choice);
		const media = window.matchMedia('(prefers-color-scheme: dark)');
		media.addEventListener('change', () => {
			if (choice === 'system') this.applyChoice('system');
		});
	},
	applyChoice(next: ThemeChoice) {
		choice = next;
		localStorage.setItem(KEY, next);
		apply(next);
		dark = document.documentElement.getAttribute('data-theme') === 'halo-dark';
	},
	toggle() {
		// Cycle light → dark → system, which is the only three-way control that
		// stays honest about the OS setting.
		const next: ThemeChoice = dark ? 'light' : 'dark';
		this.applyChoice(next);
	}
};
