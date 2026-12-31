<script lang="ts" module>
	/** Kept while visiting other pages, like the filter. */
	let lastSearch = '';
</script>

<script lang="ts">
	import { afterNavigate, goto } from '$app/navigation';
	import type { Container } from '#lib/api.ts';
	import ContainerList from '#lib/components/ContainerList.svelte';
	import MachineSelect from '#lib/components/MachineSelect.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import StackList from '#lib/components/StackList.svelte';
	import { wordsOf } from '#lib/commands.ts';
	import { isRunning, listRuns, whenRunsFinish } from '#lib/deployment.svelte.ts';
	import {
		currentFilter,
		LOCAL,
		linkTo,
		rememberFilter,
		stackLink,
		type Machine
	} from '#lib/machine.ts';
	import { watchAllStacks } from '#lib/stacks.svelte.ts';
	import { needsAttention } from '#lib/state.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const docker = watchAllStacks();
	whenRunsFinish(() => listRuns().filter(isRunning).length, docker.refresh);

	/** Id of the only machine to show, if any. */
	const selected = $derived(currentFilter());
	// Not in an effect: the address changes just before this page goes away.
	afterNavigate(() => rememberFilter(currentFilter()));

	const several = $derived(docker.machines.length > 1);
	const machines = $derived(
		docker.machines.filter(({ id }) => selected === null || id === selected)
	);
	/** What Cale knows of each machine shown. Nothing for the offline ones, it may be outdated. */
	const answers = $derived(
		machines.flatMap((machine) => {
			const listing = machine.connected ? docker.listings[machine.id] : undefined;
			return listing ? [{ machine, listing }] : [];
		})
	);

	let search = $state(lastSearch);
	const words = $derived(wordsOf(search));

	/** Each word can be in a different place, such as "nas postgres". */
	function matches(machine: Machine, containers: Container[], stack = '') {
		const text = [
			stack,
			machine.name,
			...containers.flatMap(({ name, service, image }) => [name, service ?? '', image])
		]
			.join('\n')
			.toLowerCase();
		return words.every((word) => text.includes(word));
	}

	const all = $derived(
		answers
			.flatMap(({ machine, listing }) => listing.stacks.map((stack) => ({ stack, machine })))
			.sort(
				(a, b) =>
					Number(needsAttention(b.stack.containers)) - Number(needsAttention(a.stack.containers)) ||
					a.stack.name.localeCompare(b.stack.name)
			)
	);
	const stacks = $derived(
		all.filter(({ stack, machine }) => matches(machine, stack.containers, stack.name))
	);
	const troubled = $derived(
		all.filter(({ stack }) => needsAttention(stack.containers)).length
	);
	const standalone = $derived(
		answers
			.map(({ machine, listing }) => ({
				machine,
				containers: listing.standalone.filter((container) => matches(machine, [container]))
			}))
			.filter(({ containers }) => containers.length)
	);

	const notices = $derived(
		machines.flatMap(({ id, name, connected }) => {
			if (!connected) return [{ id, text: `${name} is offline, its stacks are not shown.` }];
			const problem = docker.problems[id];
			return problem ? [{ id, text: several ? `${name}: ${problem}` : problem }] : [];
		})
	);
	const loading = $derived(
		!docker.machines.length ||
			machines.some(({ id, connected }) => connected && !docker.listings[id] && !docker.problems[id])
	);

	let searchInput: HTMLInputElement;
	let list = $state<ReturnType<typeof StackList>>();

	function onSearchKey(event: KeyboardEvent) {
		if (event.isComposing) return;
		if (event.key === 'ArrowDown') list?.focusFirst();
		else if (event.key === 'Escape') search = lastSearch = '';
		else if (event.key === 'Enter' && words.length && stacks.length) {
			const { stack, machine } = stacks[0];
			goto(linkTo(machine.id, stackLink(stack.name)));
		} else return;
		event.preventDefault();
	}

	function onWindowKey(event: KeyboardEvent) {
		if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey) return;
		if ((event.target as Element).closest('input, textarea, select, dialog, [contenteditable]')) {
			return;
		}
		event.preventDefault();
		searchInput.select();
	}
</script>

<svelte:head>
	<title>Stacks | Cale</title>
</svelte:head>

<svelte:window onkeydown={onWindowKey} />

<Shell username={data.user.username} problem={docker.problem} onretry={docker.refresh}>
	<div class="toolbar">
		<h1>Stacks</h1>
		<input
			type="search"
			aria-label="Search stacks"
			placeholder="Search a stack, service or image ( / )"
			autocomplete="off"
			autocapitalize="none"
			spellcheck="false"
			bind:this={searchInput}
			bind:value={search}
			oninput={() => (lastSearch = search)}
			onkeydown={onSearchKey}
		/>
		<MachineSelect machines={docker.machines} />
		<a href={linkTo(selected ?? LOCAL, '/new-stack')}>New stack</a>
	</div>

	{#each notices as { id, text } (id)}
		<p class="notice" role="status">{text}</p>
	{/each}

	{#if all.length}
		<p>
			{words.length ? `${stacks.length} of ${all.length}` : all.length}
			{all.length === 1 ? 'stack' : 'stacks'}{#if troubled},
				<span class="fault">{troubled} with a problem</span>{/if}
		</p>
	{/if}

	{#if stacks.length}
		<StackList bind:this={list} {stacks} showMachines={several} onchanged={docker.refresh} />
	{:else if all.length}
		<p>No stack matches this search.</p>
	{:else if docker.machines.length && !machines.length}
		<p>This machine was removed from Cale. Choose another one at the top of the page.</p>
	{:else if !loading && !notices.length}
		<p>
			No stacks yet. Create one here, or start one with <code>docker compose up -d</code> and it shows
			up.
		</p>
	{/if}
	{#if loading && !docker.problem}
		<p>Loading stacks...</p>
	{/if}

	{#if standalone.length}
		<h2>Other containers</h2>
		<p>Started without a compose file.</p>
		{#each standalone as { machine, containers } (machine.id)}
			{#if several}
				<h3>{machine.name}</h3>
			{/if}
			<ContainerList {containers} onchanged={docker.refresh} machine={machine.id} />
		{/each}
	{/if}
</Shell>

<style>
	.toolbar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
		margin-bottom: var(--space-2);
	}

	input {
		flex: 1 1 16rem;
		min-width: 0;
		height: 2.5rem;
		padding: 0 0.75rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: var(--color-bg);
	}

	a {
		padding: 0.5rem 1rem;
		border-radius: var(--radius);
		background: var(--color-accent);
		color: var(--color-on-accent);
		font-weight: 600;
		text-decoration: none;
	}

	a:hover {
		background: var(--color-accent-hover);
	}

	h1 {
		margin-right: var(--space-2);
		font-size: 1.5rem;
		font-weight: 600;
		line-height: 1.15;
		letter-spacing: -0.02em;
	}

	h2 {
		margin-top: var(--space-5);
		font-size: 1.25rem;
		font-weight: 600;
	}

	h3 {
		margin: var(--space-3) 0 var(--space-2);
		font-size: 1rem;
		font-weight: 600;
	}

	p {
		margin: var(--space-1) 0 var(--space-2);
		color: var(--color-muted);
	}

	.notice {
		color: var(--color-watch);
	}

	.fault {
		color: var(--color-fault);
	}
</style>
