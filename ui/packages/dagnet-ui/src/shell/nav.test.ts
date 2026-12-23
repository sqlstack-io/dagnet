import { describe, expect, it } from 'vitest';
import type { Component } from 'svelte';
import { navigation, type NavGroup, type NavItem } from './nav';

type Method = 'listRuns' | 'listJobs' | 'listLocations' | 'listAccounts';
type Capability = 'view' | 'user.manage';
type Item = NavItem<object, Method, Capability> & { gpuOnly?: true };

const icon = (() => {}) as unknown as Component;
const NAV: NavGroup<Item>[] = [
	{ section: 'Operate', items: [{ label: 'Runs', href: '/runs', icon, loads: 'listRuns', wholeTarget: true }, { label: 'Jobs', href: '/jobs', icon, loads: 'listJobs', wholeTarget: true, gpuOnly: true }] },
	{ section: 'Platform', items: [{ label: 'Locations', href: '/locations', icon, loads: 'listLocations' }] },
	{ section: 'Settings', settings: true, requires: ['user.manage'], items: [{ label: 'People', href: '/settings/people', icon, loads: 'listAccounts', requires: ['user.manage'] }] }
];
const nav = navigation<object, Method, Capability, Item, { gpu: boolean }>(NAV, [[/^\/plan$/, 'Plan']], (item, context) => !item.gpuOnly || context?.gpu === true);
const serving = (...methods: Method[]) => ({ supports: (method: Method) => methods.includes(method) });
const labels = (groups: NavGroup<Item>[]) => groups.map((group) => [group.section, group.items.map((item) => item.label)]);

describe('visibleNav', () => {
	it('shows only pages the server can load and drops groups left empty', () => {
		expect(labels(nav.visibleNav(serving('listRuns'), ['view']))).toEqual([['Operate', ['Runs']]]);
	});

	it('hides a group and its entries from people without its capability, even when the server serves them', () => {
		const client = serving('listRuns', 'listAccounts');
		expect(labels(nav.visibleNav(client, ['view']))).toEqual([['Operate', ['Runs']]]);
		expect(labels(nav.visibleNav(client, ['view', 'user.manage']))).toEqual([['Operate', ['Runs']], ['Settings', ['People']]]);
	});

	it("applies the app's own reason to hide an entry", () => {
		const client = serving('listRuns', 'listJobs');
		expect(labels(nav.visibleNav(client, ['view'], { gpu: false }))).toEqual([['Operate', ['Runs']]]);
		expect(labels(nav.visibleNav(client, ['view'], { gpu: true }))).toEqual([['Operate', ['Runs', 'Jobs']]]);
	});
});

describe('pagesBeyondTarget', () => {
	it('offers only the pages that do not list the whole target', () => {
		expect(nav.pagesBeyondTarget(serving('listRuns', 'listLocations'), ['view']).map((item) => item.label)).toEqual(['Locations']);
	});
});

describe('pageAvailable', () => {
	it.each([
		['/runs', true],
		['/runs/42', true],
		['/locations', false],
		['/locations/eu', false],
		['/plan', true]
	])('%s: %s', (path, expected) => {
		expect(nav.pageAvailable(serving('listRuns'), path)).toBe(expected);
	});
});

describe('pageLabel', () => {
	it.each([
		['/runs/42', 'Runs'],
		['/settings/people/ada', 'People'],
		['/plan', 'Plan'],
		['/elsewhere', 'This page']
	])('%s is %s', (path, expected) => {
		expect(nav.pageLabel(path)).toBe(expected);
	});
});
