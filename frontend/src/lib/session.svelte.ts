import { api, ApiError } from './api';

// Module-level runes are private; consumers read through this object so nothing
// is exported as a reassigned `$state` binding.
let authenticated = $state(false);
let checked = $state(false);

export const session = {
	get authenticated() {
		return authenticated;
	},
	get checked() {
		return checked;
	},
	async check() {
		try {
			await api.me();
			authenticated = true;
		} catch (err) {
			if (!(err instanceof ApiError)) throw err;
			authenticated = false;
		} finally {
			checked = true;
		}
	},
	set(value: boolean) {
		authenticated = value;
		checked = true;
	}
};
