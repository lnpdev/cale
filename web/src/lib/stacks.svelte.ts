import { onMount } from 'svelte';
import { goto } from '$app/navigation';
import { ApiError, getStacks, type StackListing } from './api.ts';

const REFRESH_INTERVAL = 5000;

/** Keeps the list of stacks up to date while the calling component is mounted. */
export function watchStacks() {
	let listing = $state.raw<StackListing>();
	let problem = $state('');
	let stopped = false;

	async function refresh() {
		try {
			listing = await getStacks();
			problem = '';
		} catch (cause) {
			if (cause instanceof ApiError && cause.code === 'unauthorized') {
				stopped = true;
				await goto('/login');
				return;
			}
			// The last known list stays on screen.
			problem = cause instanceof ApiError ? cause.message : 'Something went wrong';
		}
	}

	onMount(() => {
		let timer: ReturnType<typeof setTimeout>;

		// Waits for the answer before scheduling the next call, so slow ones never pile up.
		async function poll() {
			if (!document.hidden) await refresh();
			if (!stopped) timer = setTimeout(poll, REFRESH_INTERVAL);
		}
		poll();

		return () => {
			stopped = true;
			clearTimeout(timer);
		};
	});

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
