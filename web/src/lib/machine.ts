import { page } from '$app/state';

// The machine is part of the address, so a link or a second tab never acts on another
// machine that has a stack with the same name.

/** Id of the machine shown, `local` for the one Cale runs on. */
export const currentMachine = () => page.url.searchParams.get('machine') ?? 'local';

/** Keeps the current machine in the address of another page. */
export const link = (path: string) => linkTo(currentMachine(), path);

export function linkTo(machine: string, path: string) {
	if (machine === 'local') return path;
	return `${path}${path.includes('?') ? '&' : '?'}machine=${encodeURIComponent(machine)}`;
}
