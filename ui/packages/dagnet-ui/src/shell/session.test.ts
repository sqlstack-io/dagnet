import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '../api-errors';
import { csrfToken, personSession, signIn, signOutFor } from './session';

const answer = (status: number, body: unknown = {}) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

afterEach(() => vi.unstubAllGlobals());

describe('loginWithPassword', () => {
	it.each([
		[204, 'ok'],
		[401, 'rejected'],
		[429, 'throttled'],
		[503, 'unavailable']
	] as const)('reads a %i answer as %s', async (status, expected) => {
		vi.stubGlobal('fetch', vi.fn(async () => new Response(null, { status })));
		expect(await signIn().loginWithPassword('ada', 'secret')).toBe(expected);
	});

	it('posts the name and password as JSON to the server it was given', async () => {
		const fetched = vi.fn(async (_address: string, _init?: RequestInit) => new Response(null, { status: 204 }));
		vi.stubGlobal('fetch', fetched);
		await signIn('https://control.example').loginWithPassword('ada', 'secret');
		const [address, init] = fetched.mock.calls[0];
		expect(address).toBe('https://control.example/api/auth/password/login');
		expect(init?.method).toBe('POST');
		expect(JSON.parse(String(init?.body))).toEqual({ username: 'ada', password: 'secret' });
	});
});

describe('keysOnly', () => {
	it.each([
		[answer(200, { login_mode: 'keys' }), true],
		[answer(200, { login_mode: 'password' }), false],
		[answer(503), false]
	])('reads the login mode', async (response, expected) => {
		vi.stubGlobal('fetch', vi.fn(async () => response));
		expect(await signIn().keysOnly()).toBe(expected);
	});
});

describe('csrfToken', () => {
	it('reads only the named cookie, keeping an = inside its value', () => {
		expect(csrfToken('__Host-sqb-csrf=other; __Host-dgn-csrf=a=b', '__Host-dgn-csrf')).toBe('a=b');
	});

	it('sends the trusted-proxy proof when no cookie holds a token', () => {
		expect(csrfToken('__Host-sqb-csrf=other', '__Host-dgn-csrf')).toBe('trusted-proxy');
	});
});

describe('signOutFor', () => {
	it.each([
		[{ login_mode: 'password' }, { kind: 'session' }],
		[{ login_mode: 'oidc' }, { kind: 'session' }],
		[{ login_mode: 'trusted_proxy', logout_url: 'https://proxy.example/out' }, { kind: 'link', href: 'https://proxy.example/out' }],
		[{ login_mode: 'trusted_proxy' }, null],
		[{ login_mode: 'keys' }, null],
		[{ login_mode: 'disabled' }, null]
	] as const)('signs a %o session out by %o', (bootstrap, expected) => {
		expect(signOutFor(bootstrap)).toEqual(expected);
	});
});

describe('personSession', () => {
	const names = { cookie: '__Host-dgn-csrf', header: 'x-dgn-csrf' };

	it('reads no session as null and any other failure as an error', async () => {
		vi.stubGlobal('fetch', vi.fn(async () => new Response(null, { status: 401 })));
		expect(await personSession(names).bootstrap()).toBeNull();
		vi.stubGlobal('fetch', vi.fn(async () => new Response('down', { status: 503 })));
		await expect(personSession(names).bootstrap()).rejects.toEqual(new ApiError('down', 503));
	});

	it('signs out with the CSRF header the host names', async () => {
		const fetched = vi.fn(async (_address: string, _init?: RequestInit) => new Response(null, { status: 204 }));
		vi.stubGlobal('fetch', fetched);
		vi.stubGlobal('document', { cookie: '__Host-dgn-csrf=token' });
		await personSession(names, 'https://control.example').logout();
		const [address, init] = fetched.mock.calls[0];
		expect(address).toBe('https://control.example/api/auth/logout');
		expect(init?.method).toBe('POST');
		expect(init?.headers).toEqual({ 'x-dgn-csrf': 'token' });
	});
});
