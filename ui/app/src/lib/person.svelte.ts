import { bootFailure, type BootFailure } from '@sqlstack/dagnet-ui/shell/boot-failure';
import { ApiError } from '@sqlstack/dagnet-ui/api-errors';
import { csrfToken, personSession, signOutFor, type PersonBootstrap } from '@sqlstack/dagnet-ui/shell/session';
import { PRODUCT } from '$lib/app';

const session = personSession({ cookie: '__Host-dgn-csrf', header: 'x-dgn-csrf' });

/** The signed-in person, read once when the app opens; every request still checks its own access. */
class Person {
	bootstrap = $state<PersonBootstrap | null>(null);
	/** The server has no session for this browser. */
	signedOut = $state(false);
	failure = $state<BootFailure | null>(null);
	readonly signOut = $derived(signOutFor(this.bootstrap));

	async start() {
		try {
			this.bootstrap = await session.bootstrap();
			this.signedOut = this.bootstrap === null;
		} catch (error) {
			this.failure = bootFailure(error, PRODUCT, 'dgn server');
		}
	}

	/** Whether job graphs draw their jobs by folder, as the person last chose. */
	readonly jobGraphFolders = $derived(this.bootstrap?.preferences.job_graph_folders ?? false);

	async setJobGraphFolders(on: boolean) {
		const response = await fetch('/api/control/preferences/job_graph_folders', {
			method: 'PUT',
			credentials: 'same-origin',
			headers: { accept: 'application/json', 'content-type': 'application/json', 'x-dgn-csrf': csrfToken(document.cookie, '__Host-dgn-csrf') },
			body: JSON.stringify({ value: on })
		});
		if (response.status === 401) return this.sessionEnded();
		if (!response.ok) throw new ApiError((await response.text()) || response.statusText, response.status);
		if (this.bootstrap) this.bootstrap.preferences.job_graph_folders = on;
	}

	/** A read found the session gone, so the layout sends the person to sign in again. */
	sessionEnded() {
		this.bootstrap = null;
		this.signedOut = true;
	}

	async endSession() {
		await session.logout();
		location.reload();
	}
}

export const person = new Person();
