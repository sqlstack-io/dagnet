import { render } from 'svelte/server';
import { expect, it } from 'vitest';
import ScopeSwitcher from './scope-switcher.svelte';

it('omits an empty location menu without hiding snapshot controls', () => {
	const current = { id: 'shop', name: 'Shop', detail: 'dev' };
	const props = { current, choices: [current], onchoose: () => {} };
	expect(render(ScopeSwitcher, { props }).body).not.toContain('<div');
	const choices = [current, { ...current, id: 'returns', name: 'Returns' }];
	const multiple = render(ScopeSwitcher, { props: { ...props, choices } }).body;
	expect(multiple).toContain('Switch location');
	expect(multiple).not.toContain('sizer');
	for (const enabled of [true, false]) {
		const snapshots = { allow_named_snapshots: enabled, snapshots: [] };
		const { body } = render(ScopeSwitcher, { props: { ...props, snapshots } });
		expect(body).toContain(enabled ? 'Switch snapshot' : 'Locked on dev');
	}
});
