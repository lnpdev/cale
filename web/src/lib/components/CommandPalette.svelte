<!-- Opens any stack or runs an action on it from the keyboard. Mounted only while it is open. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { findCommands, listCommands, type Command } from '#lib/commands.ts';
	import { startRun } from '#lib/deployment.svelte.ts';
	import { watchAllStacks } from '#lib/stacks.svelte.ts';

	let { onclose }: { onclose: () => void } = $props();

	const MAX_RESULTS = 30;

	const docker = watchAllStacks();
	const several = $derived(docker.machines.length > 1);

	const commands = $derived(
		listCommands(
			docker.machines
				.filter(({ connected }) => connected)
				.flatMap((machine) =>
					(docker.listings[machine.id]?.stacks ?? []).map((stack) => ({ stack, machine }))
				)
				.sort((a, b) => a.stack.name.localeCompare(b.stack.name))
		)
	);

	let query = $state('');
	const results = $derived(findCommands(commands, query).slice(0, MAX_RESULTS));

	/** An id rather than a position, the list can change while it is refreshed. */
	let selectedId = $state('');
	const selected = $derived(results.find(({ id }) => id === selectedId) ?? results[0]);

	let dialog: HTMLDialogElement;
	let list = $state<HTMLUListElement>();

	onMount(() => dialog.showModal());

	function execute({ href, run }: Command) {
		dialog.close();
		if (run) startRun(run.machine, run.stack, run.action);
		else if (href) goto(href);
	}

	function move(step: number) {
		if (!results.length) return;
		const index = results.indexOf(selected);
		const next = (index + step + results.length) % results.length;
		selectedId = results[next].id;
		list?.children[next]?.scrollIntoView({ block: 'nearest' });
	}

	function onkeydown(event: KeyboardEvent) {
		// Enter also validates the text of an input method.
		if (event.isComposing) return;
		if (event.key === 'ArrowDown') move(1);
		else if (event.key === 'ArrowUp') move(-1);
		else if (event.key === 'Enter' && !event.repeat && selected) execute(selected);
		else return;
		event.preventDefault();
	}
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
	bind:this={dialog}
	aria-label="Commands"
	{onclose}
	onclick={(event) => event.target === dialog && dialog.close()}
>
	<div class="content">
		<!-- svelte-ignore a11y_autofocus -->
		<input
			type="text"
			role="combobox"
			aria-label="Search a stack or an action"
			aria-expanded="true"
			aria-controls="commands"
			aria-activedescendant={selected ? `command-${results.indexOf(selected)}` : undefined}
			aria-autocomplete="list"
			autocomplete="off"
			autocapitalize="none"
			spellcheck="false"
			placeholder="Stack, service or action"
			autofocus
			bind:value={query}
			oninput={() => (selectedId = '')}
			{onkeydown}
		/>

		<ul id="commands" role="listbox" aria-label="Results" bind:this={list}>
			{#each results as command, index (command.id)}
				<!-- The keyboard is handled by the input, which keeps the focus. -->
				<!-- svelte-ignore a11y_click_events_have_key_events -->
				<li
					id="command-{index}"
					role="option"
					tabindex="-1"
					aria-selected={command === selected}
					onclick={() => execute(command)}
				>
					<span class="label">{command.label}</span>
					<span class="target">{command.target}</span>
					{#if several && command.machine}
						<span class="machine">{command.machine}</span>
					{/if}
				</li>
			{/each}
		</ul>

		{#if !results.length}
			<p role="status">Nothing found. To run an action, type a stack and what to do.</p>
		{/if}
		<p class="hint">
			Add a word after the name: logs, files, history, redeploy, pull, restart, start or stop.
		</p>
	</div>
</dialog>

<style>
	dialog {
		width: min(40rem, calc(100vw - 2rem));
		margin: 12vh auto auto;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: var(--color-bg);
		color: inherit;
	}

	dialog::backdrop {
		background: rgb(0 0 0 / 0.4);
	}

	input {
		width: 100%;
		height: 3.25rem;
		padding: 0 1rem;
		border: 0;
		border-bottom: 1px solid var(--color-line);
		outline: none;
		background: none;
		font-size: 1.125rem;
	}

	ul {
		overflow-y: auto;
		max-height: 50vh;
		list-style: none;
	}

	li {
		display: flex;
		align-items: baseline;
		gap: var(--space-2);
		padding: 0.5rem 1rem;
		cursor: pointer;
	}

	li:hover {
		background: var(--color-zinc);
	}

	li[aria-selected='true'] {
		background: var(--color-accent);
		color: var(--color-on-accent);
	}

	.target {
		min-width: 0;
		font-weight: 600;
		overflow-wrap: anywhere;
	}

	.machine {
		margin-left: auto;
		font-size: 0.875rem;
	}

	p {
		padding: 0.75rem 1rem;
		color: var(--color-muted);
	}

	.hint {
		border-top: 1px solid var(--color-line);
		font-size: 0.875rem;
	}
</style>
