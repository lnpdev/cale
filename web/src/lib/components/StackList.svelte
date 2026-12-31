<!-- One line per stack, with its usual actions. Unfolds to show its containers. -->
<script lang="ts">
	import { isActive, type Stack } from '#lib/api.ts';
	import { describe, getRun, isRunning, startRun } from '#lib/deployment.svelte.ts';
	import { linkTo, logsLink, stackLink, type Machine } from '#lib/machine.ts';
	import { mostUrgent, summarize } from '#lib/state.ts';
	import ContainerList from './ContainerList.svelte';
	import MachineTag from './MachineTag.svelte';
	import StateLabel from './StateLabel.svelte';

	interface Props {
		stacks: { stack: Stack; machine: Machine }[];
		/** Not needed when there is only one machine. */
		showMachines: boolean;
		/** Called after an action on a container, to refresh the list. */
		onchanged: () => Promise<void>;
	}

	let { stacks, showMachines, onchanged }: Props = $props();

	let list: HTMLUListElement;

	/** Keys of the unfolded stacks. */
	let unfolded = $state<string[]>([]);

	function toggle(key: string, open = !unfolded.includes(key)) {
		unfolded = unfolded.filter((other) => other !== key);
		if (open) unfolded.push(key);
	}

	export function focusFirst() {
		list.querySelector<HTMLElement>('a.open')?.focus();
	}

	/** Up and down go through the stacks, right and left unfold and fold them. */
	function onkeydown(event: KeyboardEvent, key: string, foldable: boolean) {
		if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
		if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
			const links = [...list.querySelectorAll<HTMLElement>('a.open')];
			const index = links.indexOf(event.currentTarget as HTMLElement);
			links[index + (event.key === 'ArrowDown' ? 1 : -1)]?.focus();
		} else if (foldable && event.key === 'ArrowRight') toggle(key, true);
		else if (foldable && event.key === 'ArrowLeft') toggle(key, false);
		else return;
		event.preventDefault();
	}
</script>

<ul bind:this={list}>
	{#each stacks as { stack, machine } (`${machine.id}/${stack.name}`)}
		{@const key = `${machine.id}/${stack.name}`}
		{@const { containers } = stack}
		{@const summary = summarize(containers)}
		{@const urgent = mostUrgent(containers)}
		{@const run = getRun(machine.id, stack.name)}
		{@const busy = isRunning(run)}
		{@const open = containers.length > 0 && unfolded.includes(key)}
		<li>
			<div class={['row', { 'with-machine': showMachines }]}>
				{#if containers.length}
					<button
						class="fold"
						aria-expanded={open}
						aria-label="Containers of {stack.name}"
						onclick={() => toggle(key)}
					>
						<svg class={{ open }} viewBox="0 0 12 12" aria-hidden="true">
							<path d="M4 1 9 6 4 11" fill="none" stroke="currentColor" stroke-width="2" />
						</svg>
					</button>
				{:else}
					<span></span>
				{/if}

				<div class="stack">
					<a
						class="open"
						href={linkTo(machine.id, stackLink(stack.name))}
						onkeydown={(event) => onkeydown(event, key, containers.length > 0)}>{stack.name}</a
					>
					<div class="services">{containers.map((c) => c.service ?? c.name).join(', ')}</div>
				</div>

				{#if showMachines}
					<MachineTag name={machine.name} />
				{/if}

				<div class="state">
					{#if busy && run?.deployment}
						{describe(run.deployment)}
					{:else}
						<StateLabel state={summary.state} text={summary.text} />
					{/if}
				</div>

				<div class="actions">
					{#if urgent}
						<a
							href={logsLink(machine.id, urgent.name, stack.name)}
							aria-label="Logs of {stack.name}">Logs</a
						>
						{@const action = containers.some(isActive) ? 'restart' : 'start'}
						<button
							disabled={busy}
							aria-label="{action === 'restart' ? 'Restart' : 'Start'} {stack.name}"
							onclick={() => startRun(machine.id, stack.name, action)}
						>
							{action === 'restart' ? 'Restart' : 'Start'}
						</button>
					{/if}
					<button
						disabled={busy}
						aria-label="{urgent ? 'Redeploy' : 'Deploy'} {stack.name}"
						onclick={() => startRun(machine.id, stack.name, 'deploy')}
					>
						{urgent ? 'Redeploy' : 'Deploy'}
					</button>
				</div>
			</div>

			{#if open}
				<div class="containers">
					<ContainerList
						{containers}
						{onchanged}
						disabled={busy}
						machine={machine.id}
						stack={stack.name}
					/>
				</div>
			{/if}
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

	.row {
		position: relative;
		display: grid;
		grid-template-columns: 2rem minmax(0, 1fr) minmax(0, 14rem) 15rem;
		align-items: center;
		gap: var(--space-2) var(--space-3);
		padding: 0.375rem 0.75rem 0.375rem 0.5rem;
	}

	.with-machine {
		grid-template-columns: 2rem minmax(0, 1fr) minmax(0, 9rem) minmax(0, 14rem) 15rem;
	}

	.row:hover {
		background: var(--color-zinc);
	}

	.stack {
		min-width: 0;
	}

	.open {
		color: inherit;
		font-weight: 600;
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	/* The whole line opens the stack, except its buttons. */
	a.open::after {
		position: absolute;
		inset: 0;
		content: '';
	}

	a.open:focus-visible {
		outline: none;
	}

	a.open:focus-visible::after {
		outline: 2px solid var(--color-accent);
		outline-offset: -2px;
	}

	.row:hover a.open {
		text-decoration: underline;
	}

	.services {
		overflow: hidden;
		color: var(--color-muted);
		font-size: 0.875rem;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.fold,
	.actions {
		/* Above the link that covers the line. */
		position: relative;
		z-index: 1;
	}

	.fold {
		display: grid;
		place-items: center;
		width: 2rem;
		height: 2rem;
		padding: 0;
		border: 0;
		color: var(--color-muted);
	}

	svg {
		width: 0.75rem;
	}

	svg.open {
		rotate: 90deg;
	}

	.actions {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 0.375rem;
	}

	.actions a {
		padding: 0.25rem 0.5rem;
		color: var(--color-accent);
	}

	button {
		min-height: 2rem;
		padding: 0 0.625rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: none;
		cursor: pointer;
	}

	button:hover {
		background: var(--color-line);
	}

	button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	.containers {
		padding: 0.25rem 0.75rem 0.75rem 3.5rem;
	}

	@media (max-width: 60rem) {
		.row {
			grid-template-columns: 2rem minmax(0, 1fr);
		}

		.row > :global(:nth-child(n + 3)) {
			grid-column: 2;
		}

		.actions {
			justify-content: flex-start;
		}

		.actions a {
			padding-left: 0;
		}

		.containers {
			padding-left: 0.75rem;
		}
	}
</style>
