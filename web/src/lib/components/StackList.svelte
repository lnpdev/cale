<script lang="ts">
	import type { Container, ContainerState, Stack } from '#lib/api.ts';
	import { linkTo, type Machine } from '#lib/machine.ts';
	import MachineTag from './MachineTag.svelte';
	import StateLabel from './StateLabel.svelte';

	interface Props {
		stacks: { stack: Stack; machine: Machine }[];
		/** Not needed when there is only one machine. */
		showMachines: boolean;
	}

	let { stacks, showMachines }: Props = $props();

	// The first state found in a stack gives its shape, so problems come first.
	const PRIORITY: ContainerState[] = [
		'failed',
		'restarting',
		'unhealthy',
		'running',
		'paused',
		'stopped'
	];

	/** Such as "1 failed, 2 running". */
	function summarize(containers: Container[]) {
		if (!containers.length) return { state: 'stopped' as const, text: 'Not deployed' };

		const counts = PRIORITY.map((state) => ({
			state,
			count: containers.filter((c) => c.state === state).length
		})).filter(({ count }) => count > 0);

		return {
			state: counts[0].state,
			text: counts.map(({ state, count }) => `${count} ${state}`).join(', ')
		};
	}
</script>

<ul>
	{#each stacks as { stack, machine } (`${machine.id}/${stack.name}`)}
		{@const summary = summarize(stack.containers)}
		<li>
			<a
				class={{ 'with-machine': showMachines }}
				href={linkTo(machine.id, `/stacks/${encodeURIComponent(stack.name)}`)}
			>
				<span class="stack">
					<span class="name">{stack.name}</span>
					<span class="services">
						{stack.containers.map((c) => c.service ?? c.name).join(', ')}
					</span>
				</span>
				{#if showMachines}
					<MachineTag name={machine.name} />
				{/if}
				<StateLabel state={summary.state} text={summary.text} />
				<svg viewBox="0 0 12 12" aria-hidden="true">
					<path d="M4 1 9 6 4 11" fill="none" stroke="currentColor" stroke-width="2" />
				</svg>
			</a>
		</li>
	{/each}
</ul>

<style>
	ul {
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
		list-style: none;
	}

	li + li {
		border-top: 1px solid var(--color-line);
	}

	a {
		display: grid;
		grid-template-columns: minmax(0, 1fr) minmax(0, 18rem) 0.75rem;
		align-items: center;
		gap: var(--space-3);
		padding: 0.875rem 1rem;
		color: inherit;
		text-decoration: none;
	}

	.with-machine {
		grid-template-columns: minmax(0, 1fr) minmax(0, 10rem) minmax(0, 16rem) 0.75rem;
	}

	a:hover {
		background: var(--color-zinc);
	}

	.stack {
		display: grid;
		overflow-wrap: anywhere;
	}

	.name {
		font-size: 1.125rem;
		font-weight: 600;
	}

	a:hover .name {
		text-decoration: underline;
	}

	.services,
	svg {
		color: var(--color-muted);
	}

	@media (max-width: 45rem) {
		a {
			grid-template-columns: minmax(0, 1fr) 0.75rem;
			gap: var(--space-2) var(--space-3);
		}

		svg {
			grid-area: 1 / 2 / span 2;
		}

		.with-machine svg {
			grid-row-end: span 3;
		}
	}
</style>
