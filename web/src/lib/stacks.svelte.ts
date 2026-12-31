import { onMount } from 'svelte';
import { goto } from '$app/navigation';
import { ApiError, getAgents, getStacks, type StackListing } from './api.ts';
import { withAgents, type Machine } from './machine.ts';

const REFRESH_INTERVAL = 5000;
/** One machine that hangs must not hold back the others. */
const MACHINE_TIMEOUT = 10_000;

const messageOf = (cause: unknown) =>
	cause instanceof ApiError ? cause.message : 'Something went wrong';

/** Calls `refresh` again and again while the calling component is mounted. */
function poll(refresh: () => Promise<void>) {
	onMount(() => {
		let stopped = false;
		let timer: ReturnType<typeof setTimeout>;

		// Waits for the answer before scheduling the next call, so slow ones never pile up.
		async function next() {
			if (!document.hidden) await refresh();
			if (!stopped) timer = setTimeout(next, REFRESH_INTERVAL);
		}
		next();

		return () => {
			stopped = true;
			clearTimeout(timer);
		};
	});
}

/** Returns whether the session has ended, and opens the login page then. */
async function isLoggedOut(cause: unknown) {
	if (!(cause instanceof ApiError && cause.code === 'unauthorized')) return false;
	await goto('/login');
	return true;
}

/** Keeps the stacks of the current machine up to date while the component is mounted. */
export function watchStacks() {
	let listing = $state.raw<StackListing>();
	let problem = $state('');

	async function refresh() {
		try {
			listing = await getStacks();
			problem = '';
		} catch (cause) {
			// The last known list stays on screen.
			if (!(await isLoggedOut(cause))) problem = messageOf(cause);
		}
	}

	poll(refresh);

	return {
		/** `undefined` until the first answer. */
		get listing() {
			return listing;
		},
		get problem() {
			return problem;
		},
		refresh
	};
}

/** Last answers, so the list and the command palette open with something to show. */
let lastMachines: Machine[] = [];
let lastListings: Record<string, StackListing> = {};

/** Same as `watchStacks`, for every machine at once. */
export function watchAllStacks() {
	let machines = $state.raw(lastMachines);
	/** By machine id, like the problems. */
	let listings = $state.raw(lastListings);
	let problems = $state.raw<Record<string, string>>({});
	let problem = $state('');

	async function refreshMachine(id: string) {
		const signal = AbortSignal.timeout(MACHINE_TIMEOUT);
		let failure = '';
		try {
			const listing = await getStacks(id, signal);
			listings = lastListings = { ...listings, [id]: listing };
		} catch (cause) {
			if (await isLoggedOut(cause)) return;
			failure = signal.aborted ? 'No answer from this machine' : messageOf(cause);
		}
		problems = { ...problems, [id]: failure };
	}

	async function refresh() {
		try {
			machines = lastMachines = withAgents(await getAgents());
			problem = '';
		} catch (cause) {
			if (!(await isLoggedOut(cause))) problem = messageOf(cause);
			return;
		}
		// Each list shows up as soon as its machine answers.
		const connected = machines.filter((machine) => machine.connected);
		await Promise.all(connected.map(({ id }) => refreshMachine(id)));
	}

	poll(refresh);

	return {
		/** Empty until the first answer ever. */
		get machines() {
			return machines;
		},
		get listings() {
			return listings;
		},
		/** What went wrong with each machine, empty when all is well. */
		get problems() {
			return problems;
		},
		/** When Cale itself does not answer. */
		get problem() {
			return problem;
		},
		refresh
	};
}
