type Theme = 'dark' | 'light';

/** A module loaded outside a browser, such as during the build, has no saved theme to read or page to style. */
const browser = typeof document !== 'undefined';

/** A browser that blocks site data refuses the read and the write; the theme then lasts for the page. */
function read(): Theme {
	if (!browser) return 'dark';
	try {
		return (localStorage.getItem('sb-theme') as Theme) ?? 'dark';
	} catch {
		return 'dark';
	}
}

export const theme = $state<{ value: Theme }>({ value: read() });

function apply(t: Theme) {
	if (!browser) return;
	document.documentElement.classList.toggle('dark', t === 'dark');
	try {
		localStorage.setItem('sb-theme', t);
	} catch {
		// Not kept: see `read`.
	}
}

export function toggleTheme() {
	theme.value = theme.value === 'dark' ? 'light' : 'dark';
	apply(theme.value);
}
