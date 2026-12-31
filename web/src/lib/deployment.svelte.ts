import { onMount, untrack } from 'svelte';
import {
	ApiError,
	controlStack,
	getDeployment,
	type Deployment,
	type StackAction
} from './api.ts';
import { currentMachine } from './machine.ts';

const REFRESH_INTERVAL = 1000;
/** How long a success stays in the activity bar. */
const SUCCESS_DELAY = 5000;

const TEXTS: Record<Deployment['action'], Record<Deployment['status'], string>> = {
	deploy: { running: 'Deploying...', succeeded: 'Deployed', failed: 'Deploy failed' },
	update: { running: 'Updating...', succeeded: 'Updated', failed: 'Update failed' },
	rollback: { running: 'Rolling back...', succeeded: 'Rolled back', failed: 'Rollback failed' },
	start: { running: 'Starting...', succeeded: 'Started', failed: 'Start failed' },
	stop: { running: 'Stopping...', succeeded: 'Stopped', failed: 'Stop failed' },
	restart: { running: 'Restarting...', succeeded: 'Restarted', failed: 'Restart failed' },
	remove: { running: 'Removing...', succeeded: 'Removed', failed: 'Remove failed' }
};

export const describe = ({ action, status }: Deployment) => TEXTS[action][status];

/** An action on a stack, followed until its end whatever the page. */
export interface Run {
	machine: string;
	stack: string;
	/** `null` when it could not start, `error` tells why. */
	deployment: Deployment | null;
	error: string;
	/** Whether the activity bar shows it. */
	announced: boolean;
}

let runs = $state.raw<Record<string, Run>>({});

const keyOf = (machine: string, stack: string) => `${machine}/${stack}`;

export const getRun = (machine: string, stack: string): Run | undefined =>
	runs[keyOf(machine, stack)];

export const listRuns = () => Object.values(runs);

export const isRunning = (run: Run | undefined) => run?.deployment?.status === 'running';

function put(run: Run) {
	runs = { ...runs, [keyOf(run.machine, run.stack)]: run };
}

export function dismissRun(machine: string, stack: string) {
	const { [keyOf(machine, stack)]: _, ...others } = runs;
	runs = others;
}

/** Stacks with changes in an open editor. */
const unsaved = new Set<string>();

export function markUnsaved(machine: string, stack: string, changed: boolean) {
	if (changed) unsaved.add(keyOf(machine, stack));
	else unsaved.delete(keyOf(machine, stack));
}

async function follow(machine: string, stack: string) {
	const run = getRun(machine, stack);
	if (!run) return;

	let { deployment } = run;
	try {
		deployment = await getDeployment(stack, machine);
	} catch (cause) {
		// Logged out, or the machine was removed from Cale.
		if (cause instanceof ApiError && ['unauthorized', 'not_found'].includes(cause.code)) {
			dismissRun(machine, stack);
			return;
		}
		// Otherwise the deployment goes on without us, the next call may work.
	}

	if (!deployment) {
		dismissRun(machine, stack);
		return;
	}
	// Read again, leaving the page of the stack may have changed it in the meantime.
	put({ ...(getRun(machine, stack) ?? run), deployment });

	if (deployment.status === 'running') {
		setTimeout(() => follow(machine, stack), REFRESH_INTERVAL);
	} else if (deployment.status === 'succeeded') {
		setTimeout(() => {
			const latest = getRun(machine, stack);
			if (latest?.deployment === deployment) put({ ...latest, announced: false });
		}, SUCCESS_DELAY);
	}
}

/** Runs an action on any stack, `getRun` then tells how it goes. */
export async function startRun(machine: string, stack: string, action: StackAction) {
	if (isRunning(getRun(machine, stack))) return;

	const ignoresChanges =
		(action === 'deploy' || action === 'update') && unsaved.has(keyOf(machine, stack));
	if (
		ignoresChanges &&
		!confirm(`Your unsaved changes to ${stack} will not be applied. Deploy anyway?`)
	) {
		return;
	}

	const run: Run = {
		machine,
		stack,
		deployment: { action, status: 'running', log: '' },
		error: '',
		announced: true
	};
	put(run);
	try {
		await controlStack(stack, action, machine);
	} catch (cause) {
		const error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
		put({ ...run, deployment: null, error });
		return;
	}
	follow(machine, stack);
}

/** Calls `onfinish` each time fewer actions are running than before. */
export function whenRunsFinish(countRunning: () => number, onfinish: () => void) {
	let before = 0;
	$effect(() => {
		const now = countRunning();
		if (now < before) untrack(onfinish);
		before = now;
	});
}

/** Runs and follows actions on a stack of the current machine, for its page. */
export function watchDeployment(stack: () => string, onfinish: () => void) {
	const machine = currentMachine();
	const run = $derived(getRun(machine, stack()));
	const busy = $derived(isRunning(run));

	whenRunsFinish(() => Number(busy), onfinish);

	onMount(() => {
		const name = stack();
		let stopped = false;

		// The page already shows the result of an action that went well.
		if (getRun(machine, name)?.deployment?.status === 'succeeded') dismissRun(machine, name);

		// Picks up an action started from another browser, and shows why the last one failed.
		getDeployment(name, machine).then(
			(latest) => {
				if (stopped || busy || !latest || latest.status === 'succeeded') return;
				// An action that could not start is more recent than this one.
				if (run?.error && latest.status !== 'running') return;
				put({ machine, stack: name, deployment: latest, error: '', announced: false });
				if (latest.status === 'running') follow(machine, name);
			},
			() => {}
		);

		return () => {
			stopped = true;
			// Its result was seen here. One still running goes on in the activity bar.
			const latest = getRun(machine, name);
			if (!latest) return;
			if (isRunning(latest)) put({ ...latest, announced: true });
			else dismissRun(machine, name);
		};
	});

	return {
		/** `null` when there is nothing to show. */
		get current() {
			return run?.deployment ?? null;
		},
		get error() {
			return run?.error ?? '';
		},
		get busy() {
			return busy;
		},
		run: (action: StackAction) => startRun(machine, stack(), action),
		dismiss: () => dismissRun(machine, stack())
	};
}
