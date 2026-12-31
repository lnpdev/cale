<script lang="ts">
	import {
		ApiError,
		controlContainer,
		isActive,
		type Container,
		type ContainerAction,
		type Port
	} from '#lib/api.ts';
	import { currentMachine, logsLink } from '#lib/machine.ts';
	import PendingRemoval from './PendingRemoval.svelte';
	import StateLabel from './StateLabel.svelte';

	interface Props {
		containers: Container[];
		/** Called after an action, to refresh the list. */
		onchanged: () => Promise<void>;
		/** True while an action runs on the whole stack. */
		disabled?: boolean;
		logLinks?: boolean;
		/** Id of the machine they are on, the one of the page by default. */
		machine?: string;
		/** Name of the stack they belong to, if any. */
		stack?: string;
	}

	let {
		containers,
		onchanged,
		disabled = false,
		logLinks = true,
		machine = currentMachine(),
		stack
	}: Props = $props();

	const LABELS: Record<ContainerAction, string> = {
		start: 'Start',
		stop: 'Stop',
		restart: 'Restart',
		remove: 'Remove'
	};

	/** Ids of the containers an action is running on. */
	let busy = $state<string[]>([]);
	let error = $state('');
	let removing = $state.raw<Container>();

	const formatPort = ({ private: inside, public: outside, protocol }: Port) =>
		outside === null ? `${inside}/${protocol} (not published)` : `${outside} to ${inside}/${protocol}`;

	const actionsFor = (container: Container): ContainerAction[] =>
		isActive(container) ? ['restart', 'stop'] : ['start', 'remove'];

	async function run({ id, name }: Container, action: ContainerAction) {
		busy.push(id);
		error = '';
		try {
			await controlContainer(id, action, machine);
		} catch (cause) {
			error = `${name}: ${cause instanceof ApiError ? cause.message : 'something went wrong'}`;
		}
		await onchanged();
		busy = busy.filter((other) => other !== id);
	}
</script>

{#if error}
	<p class="error" role="alert">{error}</p>
{/if}

{#if removing}
	{@const container = removing}
	{#key container.id}
		<PendingRemoval
			text="Removing {container.name}. Its volumes are kept."
			onundo={() => (removing = undefined)}
			onremove={() => {
				removing = undefined;
				run(container, 'remove');
			}}
		/>
	{/key}
{/if}

<div class="scroll">
	<table>
		<thead>
			<tr>
				<th>Container</th>
				<th>State</th>
				<th>Image</th>
				<th>Ports</th>
				<th>Actions</th>
			</tr>
		</thead>
		<tbody>
			{#each containers as container (container.id)}
				<tr>
					<td>
						<div class="name">{container.service ?? container.name}</div>
						{#if container.service}
							<div class="muted">{container.name}</div>
						{/if}
					</td>
					<td>
						<StateLabel state={container.state} />
						<div class="muted">{container.status}</div>
					</td>
					<td>{container.image}</td>
					<td>
						{#each container.ports as port (formatPort(port))}
							<div>{formatPort(port)}</div>
						{:else}
							<span class="muted">None</span>
						{/each}
					</td>
					<td class="actions">
						{#if logLinks}
							<a
								href={logsLink(machine, container.name, stack)}
								aria-label="Logs of {container.name}">Logs</a
							>
						{/if}
						{#each actionsFor(container) as action (action)}
							<button
								aria-label="{LABELS[action]} {container.name}"
								disabled={disabled || busy.includes(container.id) || removing?.id === container.id}
								onclick={() =>
									action === 'remove' ? (removing = container) : run(container, action)}
							>
								{LABELS[action]}
							</button>
						{/each}
					</td>
				</tr>
			{/each}
		</tbody>
	</table>
</div>

<style>
	.scroll {
		overflow-x: auto;
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
	}

	table {
		width: 100%;
		min-width: 58rem;
		border-collapse: collapse;
		text-align: left;
	}

	th,
	td {
		padding: 0.5rem 1rem;
		vertical-align: top;
	}

	th {
		background: var(--color-zinc);
		font-weight: 600;
	}

	td {
		border-top: 1px solid var(--color-line);
		overflow-wrap: anywhere;
	}

	.name {
		font-weight: 600;
	}

	.muted {
		color: var(--color-muted);
	}

	.actions {
		white-space: nowrap;
	}

	button {
		min-height: 2.25rem;
		padding: 0 0.75rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: none;
		cursor: pointer;
	}

	a {
		margin-right: 0.75rem;
		color: var(--color-accent);
	}

	button + button {
		margin-left: 0.375rem;
	}

	button:hover {
		background: var(--color-zinc);
	}

	button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	.error {
		margin-bottom: var(--space-2);
		color: var(--color-fault);
		overflow-wrap: anywhere;
	}
</style>
