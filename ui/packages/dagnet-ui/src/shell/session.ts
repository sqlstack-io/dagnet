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
