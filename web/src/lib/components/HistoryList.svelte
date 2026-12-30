<script lang="ts">
	import { ApiError, getHistory, type HistoryEntry } from '#lib/api.ts';
	import { ACTION_LABELS, formatDate } from '#lib/history.ts';
	import { link } from '#lib/machine.ts';
	import HistoryStatus from './HistoryStatus.svelte';

	interface Props {
		stack: string;
		/** The list is loaded again when it changes. */
		deploying: boolean;
	}

	let { stack, deploying }: Props = $props();

	const REFRESH_INTERVAL = 2000;

	let entries = $state.raw<HistoryEntry[]>();
	let error = $state('');

	$effect(() => {
		void deploying;
		const name = stack;
		let stopped = false;
		let timer: ReturnType<typeof setTimeout>;

		async function load() {
			try {
				const latest = await getHistory(name);
				if (stopped) return;
				entries = latest;
				error = '';
			} catch (cause) {
				if (stopped) return;
				error = cause instanceof ApiError ? cause.message : 'Something went wrong';
			}
			if (entries?.some(({ status }) => status === 'running')) {
				timer = setTimeout(load, REFRESH_INTERVAL);
			}
		}
		load();

		return () => {
			stopped = true;
			clearTimeout(timer);
		};
	});
</script>

{#if error}
	<p class="error" role="alert">{error}</p>
{/if}

{#if entries?.length}
	<ul>
		{#each entries as entry (entry.id)}
			<li>
				<a href={link(`/stacks/${encodeURIComponent(stack)}/history/${entry.id}`)}>
					<span class="date">{formatDate(entry.started_at)}</span>
					<span>{ACTION_LABELS[entry.action]} by {entry.username}</span>
					<span><HistoryStatus {entry} /></span>
					<svg viewBox="0 0 12 12" aria-hidden="true">
						<path d="M4 1 9 6 4 11" fill="none" stroke="currentColor" stroke-width="2" />
					</svg>
				</a>
			</li>
		{/each}
	</ul>
	<p>Open a deployment to see its files or roll back to it. The last 50 are kept.</p>
{:else if entries}
	<p>Nothing yet. Each deployment made from Cale is kept here, with the files it used.</p>
{:else if !error}
	<p>Loading history...</p>
{/if}

<style>
	ul {
		margin-bottom: var(--space-2);
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
		list-style: none;
	}

	li + li {
		border-top: 1px solid var(--color-line);
	}

	a {
		display: grid;
		grid-template-columns: 13rem minmax(0, 1fr) 9rem 0.75rem;
		align-items: center;
		gap: var(--space-3);
		padding: 0.75rem 1rem;
		color: inherit;
		text-decoration: none;
	}

	a:hover {
		background: var(--color-zinc);
	}

	a:hover .date {
		text-decoration: underline;
	}

	.date {
		font-weight: 600;
	}

	span {
		overflow-wrap: anywhere;
	}

	svg,
	p {
		color: var(--color-muted);
	}

	.error {
		margin-bottom: var(--space-2);
		color: var(--color-fault);
	}

	@media (max-width: 45rem) {
		a {
			grid-template-columns: minmax(0, 1fr) 0.75rem;
			gap: 0.25rem var(--space-3);
		}

		span {
			grid-column: 1;
		}

		svg {
			grid-area: 1 / 2 / span 3;
		}
	}
</style>
