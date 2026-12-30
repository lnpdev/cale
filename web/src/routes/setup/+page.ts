import { redirect } from '@sveltejs/kit';
import { isSetupRequired } from '#lib/api.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	// If the server is down, still show the form: the page reports the problem.
	const setupRequired = await isSetupRequired(fetch).catch(() => true);
	if (!setupRequired) redirect(307, '/login');
};
