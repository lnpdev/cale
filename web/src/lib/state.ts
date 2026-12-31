import type { Container, ContainerState } from './api.ts';

/** Most urgent first. */
const PRIORITY: ContainerState[] = [
	'failed',
	'restarting',
	'unhealthy',
	'running',
	'paused',
	'stopped'
];

const PROBLEMS: ContainerState[] = ['failed', 'restarting', 'unhealthy'];

/** Such as "1 failed, 2 running". The most urgent state gives its shape to the whole stack. */
export function summarize(containers: Container[]) {
	if (!containers.length) return { state: 'stopped' as const, text: 'Not deployed' };

	const counts = PRIORITY.map((state) => ({
		state,
		count: containers.filter((container) => container.state === state).length
	})).filter(({ count }) => count > 0);

	return {
		state: counts[0].state,
		text: counts.map(({ state, count }) => `${count} ${state}`).join(', ')
	};
}

export const needsAttention = (containers: Container[]) =>
	containers.some(({ state }) => PROBLEMS.includes(state));

/** The container whose logs are the most likely to be wanted. */
export const mostUrgent = (containers: Container[]): Container | undefined =>
	containers.toSorted((a, b) => PRIORITY.indexOf(a.state) - PRIORITY.indexOf(b.state))[0];
