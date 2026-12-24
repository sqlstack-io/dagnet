import { bootFailure, type BootFailure } from '@sqlstack/dagnet-ui/shell/boot-failure';
import { personSession, signOutFor, type PersonBootstrap } from '@sqlstack/dagnet-ui/shell/session';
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
