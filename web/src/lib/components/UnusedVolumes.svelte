<!-- Tells when a stack left volumes behind, shows nothing otherwise. -->
<script lang="ts">
	import { ApiError, deleteVolume, getUnusedVolumes, type Volume } from '#lib/api.ts';
	import { formatDate } from '#lib/history.ts';
	import PendingRemoval from './PendingRemoval.svelte';
	import StateLabel from './StateLabel.svelte';

	interface Props {
		stack: string;
		deploying: boolean;
		/** Removing a container can free a volume. */
		containerCount: number;
	}

	let { stack, deploying, containerCount }: Props = $props();

	let volumes = $state.raw<Volume[]>([]);
	/** Name of the volume about to be deleted. */
	let removing = $state('');
	let pending = $state(false);
	let error = $state('');

	async function load(name: string) {
		try {
			const latest = await getUnusedVolumes(name);
			if (name === stack) volumes = latest;
		} catch {
			// Missing or broken files are already reported by the other tabs.
			if (name === stack) volumes = [];
		}
	}

	$effect(() => {
		void containerCount;
		if (deploying) removing = '';
		else load(stack);
	});

	async function remove(volume: string) {
		removing = '';
		pending = true;
		error = '';
		try {
			await deleteVolume(stack, volume);
		} catch (cause) {
			error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
		}
		await load(stack);
		pending = false;
	}
</script>

{#if error}
	<p class="error" role="alert">{error}</p>
{/if}

{#if volumes.length}
	<section>
		<h2>
			<StateLabel
				state="unhealthy"
				text={volumes.length === 1 ? '1 unused volume' : `${volumes.length} unused volumes`}
			/>
		</h2>
		<p>
			This stack does not use {volumes.length === 1 ? 'it' : 'them'} anymore. Deleting a volume erases
			its data for good, rolling back will not restore it.
		</p>
		<ul>
			{#each volumes as { name, created_at } (name)}
				<li>
					<span class="name">{name}</span>
					{#if created_at}
						<span class="date">Created {formatDate(Date.parse(created_at) / 1000)}</span>
					{/if}
					<button
						aria-label="Delete {name}"
						onclick={() => (removing = name)}
						disabled={deploying || pending || removing !== ''}
					>
						Delete
					</button>
				</li>
			{/each}
		</ul>
		{#if removing}
			<PendingRemoval
				text="Deleting {removing} and all its data."
				onundo={() => (removing = '')}
				onremove={() => remove(removing)}
			/>
		{/if}
	</section>
{/if}

<style>
	section {
		margin-top: var(--space-3);
		padding: 0.75rem 1rem;
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
	}

	h2 {
		font-size: 1rem;
		font-weight: 600;
	}

	ul {
		margin-top: var(--space-2);
		list-style: none;
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.25rem var(--space-3);
		padding: 0.5rem 0;
		border-top: 1px solid var(--color-line);
	}

	.name {
		margin-right: auto;
		overflow-wrap: anywhere;
	}

	p,
	.date {
		color: var(--color-muted);
	}

	button {
		min-height: 2.25rem;
		padding: 0 0.875rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: none;
		color: var(--color-fault);
		cursor: pointer;
	}

	button:hover {
		background: var(--color-zinc);
	}

	button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	.error {
		margin-top: var(--space-2);
		color: var(--color-fault);
	}
</style>
