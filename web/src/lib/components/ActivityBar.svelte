<!-- Follows the actions started from the list or the command palette, on every page. -->
<script lang="ts">
	import { page } from '$app/state';
	import { describe, dismissRun, isRunning, listRuns, type Run } from '#lib/deployment.svelte.ts';
	import { currentMachine, linkTo, stackLink } from '#lib/machine.ts';
	import StateLabel from './StateLabel.svelte';

	/** The page of a stack already shows its own actions. */
	const isOnPage = ({ machine, stack }: Run) =>
		page.route.id === '/stacks/[name]' &&
		page.params.name === stack &&
		currentMachine() === machine;

	const runs = $derived(listRuns().filter((run) => run.announced && !isOnPage(run)));
</script>

<div class="activity" role="status">
	{#each runs as run (`${run.machine}/${run.stack}`)}
		<div class="run">
			<a href={linkTo(run.machine, stackLink(run.stack))}>{run.stack}</a>
			<span class="text">
				{#if !run.deployment}
					<StateLabel state="failed" text={run.error} />
				{:else if run.deployment.status === 'failed'}
					<StateLabel state="failed" text="{describe(run.deployment)}, open the stack to see why" />
				{:else if run.deployment.status === 'succeeded'}
					<StateLabel state="running" text={describe(run.deployment)} />
				{:else}
					{describe(run.deployment)}
				{/if}
			</span>
			{#if !isRunning(run)}
				<button
					aria-label="Dismiss the result for {run.stack}"
					onclick={() => dismissRun(run.machine, run.stack)}
				>
					Dismiss
				</button>
			{/if}
		</div>
	{/each}
</div>

<style>
	.activity {
		position: sticky;
		bottom: 0;
		z-index: 2;
		overflow-y: auto;
		max-height: 40vh;
		background: var(--color-zinc);
	}

	.run {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		min-height: 2.75rem;
		padding: 0.25rem 1.25rem;
		border-top: 1px solid var(--color-line);
	}

	a {
		flex: none;
		max-width: 40%;
		color: var(--color-accent);
		font-weight: 600;
		overflow-wrap: anywhere;
	}

	.text {
		flex: 1;
		min-width: 0;
		overflow-wrap: anywhere;
	}

	button {
		flex: none;
		min-height: 2.25rem;
		padding: 0 0.75rem;
		border: 0;
		border-radius: var(--radius);
		background: none;
		cursor: pointer;
	}

	button:hover {
		background: var(--color-line);
	}
</style>
