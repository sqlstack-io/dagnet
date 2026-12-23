import { afterEach, describe, expect, it, vi } from 'vitest';
import { signIn } from './session';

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
