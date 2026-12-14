// Set the theme before the first paint so there is no flash. A stored
// choice wins; otherwise follow the OS, but still pin data-theme so
// daisyUI does not have to re-resolve the theme later.
(function () {
	try {
		var choice = localStorage.getItem('note-theme') || 'system';
		var dark =
			choice === 'dark' ||
			(choice === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
		document.documentElement.setAttribute('data-theme', dark ? 'halo-dark' : 'halo-light');
	} catch (e) {
		document.documentElement.setAttribute('data-theme', 'halo-light');
	}
})();
