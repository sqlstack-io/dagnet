import { render } from 'svelte/server';
import { expect, it } from 'vitest';
import AccountLine from '@sqlstack/dagnet-ui/shell/account-line.svelte';

const pages = import.meta.glob('../**/*.svelte', { eager: true, query: '?raw', import: 'default' }) as Record<string, string>;

it('uses shared buttons and trigger styles on app pages', () => {
	const violations: string[] = [];
	for (const [file, source] of Object.entries(pages)) {
		for (const match of source.matchAll(/<(button|[\w.]+\.Trigger)\b[^>]*>/g)) {
			if (match[1] !== 'button' && match[0].includes('buttonVariants(')) continue;
			violations.push(`${file}:${source.slice(0, match.index).split('\n').length}`);
		}
	}
	expect(violations).toEqual([]);
});

it('keeps a visible action for returning to default and for both account menus', () => {
	expect(pages['../routes/+layout.svelte']).toMatch(/<Button variant="accent" size="bar" class="[^"]*border-current"[^\n]*>Back to default/);
	for (const signOut of [{ href: '/logout' }, { end: () => {} }]) {
		const { body } = render(AccountLine, { props: { name: 'Sam', signOut } });
		expect(body).toContain('Account menu for Sam');
		expect(body).toContain('border-input');
		expect(body).toContain('bg-background');
	}
});

it('shows a shared panel note for snapshot loading, errors, disabled targets and empty lists', () => {
	const location = pages['../routes/locations/[id]/+page.svelte'];
	expect(location).toContain('<PanelNote>Loading snapshots…');
	expect(location).toContain("<PanelNote error>Couldn't load snapshots:");
	expect(location).toContain('<PanelNote>Named snapshots are off for');
	expect(location).toContain('<PanelNote>Nothing published yet.');
});
