import type { HistoryEntry } from './api.ts';

export const ACTION_LABELS: Record<HistoryEntry['action'], string> = {
	deploy: 'Deploy',
	update: 'Pull and redeploy',
	rollback: 'Rollback',
	save: 'Files saved before a rollback'
};

const dates = new Intl.DateTimeFormat('en', { dateStyle: 'medium', timeStyle: 'short' });

/** Takes a Unix time in seconds. */
export const formatDate = (time: number) => dates.format(time * 1000);

/** Such as "1 min 20 s", empty until the deployment is finished. */
export function formatDuration({ started_at, finished_at }: HistoryEntry) {
	if (finished_at === null) return '';
	const seconds = finished_at - started_at;
	const minutes = Math.floor(seconds / 60);
	return minutes ? `${minutes} min ${seconds % 60} s` : `${seconds} s`;
}
