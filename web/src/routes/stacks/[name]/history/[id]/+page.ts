import { requireUser } from '#lib/session.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params }) => ({
	user: await requireUser(fetch),
	name: params.name,
	id: params.id
});
