import { redirect } from '@sveltejs/kit';
import { getCurrentUser, isSetupRequired } from '#lib/api.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	// If the server is down, still show the form: the page reports the problem.
	const user = await getCurrentUser(fetch).catch(() => null);
	if (user) redirect(307, '/');

	return { isFirstAccount: await isSetupRequired(fetch).catch(() => false) };
};
