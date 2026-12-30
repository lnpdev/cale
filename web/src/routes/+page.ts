import { error, redirect } from '@sveltejs/kit';
import { getCurrentUser } from '#lib/api.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const user = await getCurrentUser(fetch).catch((cause: Error) => error(503, cause.message));
	if (!user) redirect(307, '/login');

	return { user };
};
