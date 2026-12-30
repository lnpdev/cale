import { onMount } from 'svelte';
import { ApiError, getDeployment, startDeployment, type Deployment } from './api.ts';

const REFRESH_INTERVAL = 1000;

/** Starts and follows the deployment of a stack while the calling component is mounted. */
export function watchDeployment(stack: () => string, onfinish: () => void) {
	let current = $state.raw<Deployment | null>(null);
	let error = $state('');
	let starting = $state(false);
	const busy = $derived(starting || current?.status === 'running');

	let timer: ReturnType<typeof setTimeout>;
	let stopped = false;

	async function follow() {
		try {
			current = await getDeployment(stack());
		} catch {
			// The deployment goes on without us, the next call may work.
		}
		if (stopped) return;
		if (current?.status === 'running') timer = setTimeout(follow, REFRESH_INTERVAL);
		else onfinish();
	}

	async function start() {
		if (busy) return;
		starting = true;
		error = '';
		current = null;
		try {
			await startDeployment(stack());
			current = { status: 'running', log: '' };
			follow();
		} catch (cause) {
			error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
		} finally {
			starting = false;
		}
	}

	onMount(() => {
		// Picks up a deployment started before a page reload or from another browser.
		getDeployment(stack()).then(
			(latest) => {
				if (stopped || busy || latest?.status !== 'running') return;
				current = latest;
				follow();
			},
			() => {}
		);

		return () => {
			stopped = true;
			clearTimeout(timer);
		};
	});

	return {
		/** `null` when there is nothing to show. */
		get current() {
			return current;
		},
		get error() {
			return error;
		},
		get busy() {
			return busy;
		},
		start,
		dismiss() {
			current = null;
			error = '';
		}
	};
}
