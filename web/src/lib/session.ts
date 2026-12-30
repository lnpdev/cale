import { error, redirect } from '@sveltejs/kit';
import { getCurrentUser, type User } from './api.ts';

/** For the `load` function of every page that needs an account. */
export async function requireUser(fetcher: typeof fetch): Promise<User> {
	const user = await getCurrentUser(fetcher).catch((cause: Error) => error(503, cause.message));
	if (!user) redirect(307, '/login');

	return user;
}
