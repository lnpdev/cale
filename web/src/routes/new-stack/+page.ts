import { error } from '@sveltejs/kit';
import { getAgents } from '#lib/api.ts';
import { withAgents } from '#lib/machine.ts';
import { requireUser } from '#lib/session.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const user = await requireUser(fetch);
	// Without this list, nothing would tell where the stack is about to be created.
	const agents = await getAgents(fetch).catch((cause: Error) => error(503, cause.message));
	return { user, machines: withAgents(agents) };
};
