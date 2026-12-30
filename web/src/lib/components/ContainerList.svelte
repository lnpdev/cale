<script lang="ts">
	import type { Container } from '#lib/api.ts';
	import StateLabel from './StateLabel.svelte';

	interface Props {
		title: string;
		containers: Container[];
		/** Name of the selected container. */
		selected: string | undefined;
		onselect: (name: string) => void;
	}

	let { title, containers, selected, onselect }: Props = $props();

	const running = $derived(containers.filter((c) => c.state === 'running').length);
</script>

<section>
	<h2>
		{title}
		{#if running < containers.length}
			<span>{running} of {containers.length} running</span>
		{/if}
	</h2>
	<ul>
		{#each containers as container (container.id)}
			<li>
				<button
					aria-pressed={container.name === selected}
					title={container.name}
					onclick={() => onselect(container.name)}
				>
					<span class="name">{container.service ?? container.name}</span>
					<StateLabel state={container.state} />
				</button>
			</li>
		{/each}
	</ul>
</section>

<style>
	h2 {
		display: flex;
		justify-content: space-between;
		gap: var(--space-2);
		padding: 0 0.625rem var(--space-1);
		font-size: 1rem;
		font-weight: 600;
		overflow-wrap: anywhere;
	}

	h2 span {
		flex: none;
		color: var(--color-muted);
		font-weight: 400;
	}

	ul {
		list-style: none;
	}

	button {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		width: 100%;
		min-height: 2.25rem;
		padding: 0 0.625rem;
		border: 0;
		border-radius: var(--radius);
		background: none;
		text-align: left;
		cursor: pointer;
	}

	button:hover,
	button[aria-pressed='true'] {
		background: var(--color-zinc);
	}

	.name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
