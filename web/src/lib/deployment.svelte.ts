import { onMount } from 'svelte';
import {
	ApiError,
	controlStack,
	getDeployment,
	type Deployment,
	type StackAction
} from './api.ts';

const REFRESH_INTERVAL = 1000;

/** Runs and follows actions on a stack while the calling component is mounted. */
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

	async function run(action: StackAction) {
		if (busy) return;
		starting = true;
		error = '';
		current = null;
		try {
			await controlStack(stack(), action);
			current = { action, status: 'running', log: '' };
			follow();
		} catch (cause) {
			error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
		} finally {
			starting = false;
		}
	}

	onMount(() => {
		// Picks up an action started from another page or browser, and shows why the last one failed.
		getDeployment(stack()).then(
			(latest) => {
				if (stopped || busy || !latest || latest.status === 'succeeded') return;
				current = latest;
				if (latest.status === 'running') follow();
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
		run,
		dismiss() {
			current = null;
			error = '';
		}
	};
}
