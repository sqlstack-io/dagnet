import { redirect } from '@sveltejs/kit';
import { to } from '$lib/app';

// Status is the one page that draws without a session, so it is where the app opens.
export const load = () => redirect(307, to('/status'));
