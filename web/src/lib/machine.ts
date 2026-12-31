import { page } from '$app/state';
import type { Agent } from './api.ts';

export interface Machine {
	/** `local` for the one Cale runs on, the id of its agent for the others. */
	id: string;
	name: string;
	connected: boolean;
}

export const LOCAL = 'local';

export const withAgents = (agents: Agent[]): Machine[] => [
	{ id: LOCAL, name: 'Main machine', connected: true },
	...agents.map(({ id, name, connected }) => ({ id: String(id), name, connected }))
];

// The machine is part of the address, so a link or a second tab never acts on another
// machine that has a stack with the same name.

/** Id of the machine a page is about. The list of stacks shows all of them instead. */
export const currentMachine = () => page.url.searchParams.get('machine') ?? LOCAL;

/** Keeps the current machine in the address of another page. */
export const link = (path: string) => linkTo(currentMachine(), path);

export const linkTo = (machine: string, path: string) =>
	machine === LOCAL ? path : withParameter(path, 'machine', machine);

/** Address of a stack, to give to `link` or `linkTo`. */
export const stackLink = (stack: string, tab?: string) =>
	`/stacks/${encodeURIComponent(stack)}${tab ? `?tab=${tab}` : ''}`;

/** Logs open next to the other containers of the stack, or on their own page without a stack. */
export const logsLink = (machine: string, container: string, stack?: string) =>
	linkTo(
		machine,
		stack === undefined
			? `/containers/${encodeURIComponent(container)}`
			: withParameter(stackLink(stack, 'logs'), 'container', container)
	);

/** Whether a navigation only changes what the current page shows, such as its tab. */
export const staysOnPage = ({ from, to }: { from: { url: URL } | null; to: { url: URL } | null }) =>
	from !== null &&
	to !== null &&
	from.url.origin === to.url.origin &&
	from.url.pathname === to.url.pathname &&
	from.url.searchParams.get('machine') === to.url.searchParams.get('machine');

/** Id of the only machine to show in the list of stacks, `null` for all of them. */
export const currentFilter = () => page.url.searchParams.get('filter');

let lastFilter: string | null = null;

/** Links back to the list then show it as it was. */
export function rememberFilter(filter: string | null) {
	lastFilter = filter;
}

export const listLink = (filter = lastFilter) =>
	filter === null ? '/' : withParameter('/', 'filter', filter);

const withParameter = (path: string, name: string, value: string) =>
	`${path}${path.includes('?') ? '&' : '?'}${name}=${encodeURIComponent(value)}`;
