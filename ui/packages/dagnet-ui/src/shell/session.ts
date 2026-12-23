import { ApiError } from '../api-errors';
import type { components } from '../schema';

/**
 * The sign-in calls a page makes before it has a session, against the server at `baseUrl`
 * (empty for the server that serves the app).
 */
export function signIn(baseUrl = '') {
	return {
		/** Signs in with a password; resolves to whether the server accepted it. */
		async loginWithPassword(username: string, password: string): Promise<'ok' | 'rejected' | 'throttled' | 'unavailable'> {
			const response = await fetch(`${baseUrl}/api/auth/password/login`, {
				method: 'POST',
				credentials: 'same-origin',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ username, password })
			});
			if (response.ok) return 'ok';
			if (response.status === 429) return 'throttled';
			return response.status === 401 ? 'rejected' : 'unavailable';
		},

		/** Whether the server takes only service account keys, so the sign-in page offers no password. */
		async keysOnly(): Promise<boolean> {
			const response = await fetch(`${baseUrl}/api/auth/login-mode`, { credentials: 'same-origin' });
			if (!response.ok) return false;
			const answer: { login_mode?: string } = await response.json();
			return answer.login_mode === 'keys';
		}
	};
}

/** What the server says about the signed-in person, as its bootstrap reports it. */
export type PersonBootstrap = components['schemas']['ControlBootstrap'];

/** The cookie a host keeps its CSRF token in, and the header writes send it back in. */
export interface CsrfNames {
	cookie: string;
	header: string;
}

/** What writes send when no sign-in cookie holds a token: behind a trusted proxy, the header itself is the proof. */
export const PROXY_CSRF_PROOF = 'trusted-proxy';

/** The CSRF token in `cookies`, or the trusted-proxy proof when no cookie holds one. */
export function csrfToken(cookies: string, cookie: string): string {
	for (const pair of cookies.split(';')) {
		const [name, ...value] = pair.trim().split('=');
		if (name === cookie) return value.join('=');
	}
	return PROXY_CSRF_PROOF;
}

/** How a person signs out: end the server session, follow the proxy's sign-out link, or not at all. */
export type SignOut = { kind: 'session' } | { kind: 'link'; href: string } | null;

/** A trusted proxy owns its sign-in, so only its sign-out link ends it; keys and disabled sign-in have none. */
export function signOutFor(bootstrap: Pick<PersonBootstrap, 'login_mode' | 'logout_url'> | null): SignOut {
	if (!bootstrap || bootstrap.login_mode === 'disabled' || bootstrap.login_mode === 'keys') return null;
	if (bootstrap.login_mode !== 'trusted_proxy') return { kind: 'session' };
	return bootstrap.logout_url ? { kind: 'link', href: bootstrap.logout_url } : null;
}

/** The calls a signed-in page makes about its own session, against the server at `baseUrl`. */
export function personSession(csrf: CsrfNames, baseUrl = '') {
	return {
		/** The signed-in person, or `null` when the server has no session for this browser. */
		async bootstrap(): Promise<PersonBootstrap | null> {
			const response = await fetch(`${baseUrl}/api/control/bootstrap`, { credentials: 'same-origin' });
			if (response.status === 401) return null;
			if (!response.ok) throw new ApiError(await response.text(), response.status);
			return response.json();
		},

		/** Ends this browser's session. */
		async logout(): Promise<void> {
			await fetch(`${baseUrl}/api/auth/logout`, {
				method: 'POST',
				credentials: 'same-origin',
				headers: { [csrf.header]: csrfToken(document.cookie, csrf.cookie) }
			});
		}
	};
}
