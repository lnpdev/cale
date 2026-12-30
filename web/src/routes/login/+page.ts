import { redirect } from '@sveltejs/kit';
import { getCurrentUser, isSetupRequired } from '#lib/api.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	// If the server is down, still show the form: submitting it reports the problem.
	const user = await getCurrentUser(fetch).catch(() => null);
	if (user) redirect(307, '/');

	const setupRequired = await isSetupRequired(fetch).catch(() => false);
	if (setupRequired) redirect(307, '/register');
};
