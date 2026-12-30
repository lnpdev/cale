<script lang="ts">
	import type { Deployment } from '#lib/api.ts';
	import StateLabel from './StateLabel.svelte';

	interface Props {
		deployment: Deployment | null;
		/** Set when the deployment could not start. */
		error: string;
		onclose: () => void;
	}

	let { deployment, error, onclose }: Props = $props();

	const TEXTS = {
		deploy: { running: 'Deploying...', succeeded: 'Deployed', failed: 'Deploy failed' },
		update: { running: 'Updating...', succeeded: 'Updated', failed: 'Update failed' },
		rollback: { running: 'Rolling back...', succeeded: 'Rolled back', failed: 'Rollback failed' },
		start: { running: 'Starting...', succeeded: 'Started', failed: 'Start failed' },
		stop: { running: 'Stopping...', succeeded: 'Stopped', failed: 'Stop failed' },
		restart: { running: 'Restarting...', succeeded: 'Restarted', failed: 'Restart failed' },
		remove: { running: 'Removing...', succeeded: 'Removed', failed: 'Remove failed' }
	};

	const text = $derived(deployment && TEXTS[deployment.action][deployment.status]);
</script>

<section>
	<div class="bar">
		<p role="status">
			{#if error}
				<StateLabel state="failed" text={error} />
			{:else if text && deployment?.status === 'failed'}
				<StateLabel state="failed" {text} />
			{:else}
				{text}
			{/if}
		</p>
		{#if deployment?.status !== 'running'}
			<button onclick={onclose}>Close</button>
		{/if}
	</div>
	{#if deployment?.log}
		<div class="log"><pre>{deployment.log}</pre></div>
	{/if}
</section>

<style>
	section {
		margin-top: var(--space-3);
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
	}

	.bar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		min-height: 3rem;
		padding: 0.25rem 1rem;
		background: var(--color-zinc);
		font-weight: 600;
	}

	button {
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

	/* Reversed, so the browser keeps it scrolled to the end while lines are added. */
	.log {
		display: flex;
		flex-direction: column-reverse;
		max-height: 18rem;
		overflow-y: auto;
	}

	pre {
		padding: var(--space-2) 1rem;
		font-size: 0.875rem;
		line-height: 1.6;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
</style>
