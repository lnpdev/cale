<script lang="ts">
	import { afterNavigate } from '$app/navigation';
	import ContainerList from '#lib/components/ContainerList.svelte';
	import MachineSelect from '#lib/components/MachineSelect.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import StackList from '#lib/components/StackList.svelte';
	import { currentFilter, LOCAL, linkTo, rememberFilter } from '#lib/machine.ts';
	import { watchAllStacks } from '#lib/stacks.svelte.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const docker = watchAllStacks();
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

	const stacks = $derived(
		answers
			.flatMap(({ machine, listing }) => listing.stacks.map((stack) => ({ stack, machine })))
			.sort((a, b) => a.stack.name.localeCompare(b.stack.name))
	);
	const standalone = $derived(answers.filter(({ listing }) => listing.standalone.length));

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
</script>

<svelte:head>
	<title>Stacks | Cale</title>
</svelte:head>

<Shell username={data.user.username} problem={docker.problem} onretry={docker.refresh}>
	{#snippet filter()}
		<MachineSelect machines={docker.machines} />
	{/snippet}

	<div class="title">
		<h1>Stacks</h1>
		<a href={linkTo(selected ?? LOCAL, '/new-stack')}>New stack</a>
	</div>

	{#if stacks.length}
		<p>Open a stack to see its containers and edit its files.</p>
	{/if}
	{#each notices as { id, text } (id)}
		<p class="notice" role="status">{text}</p>
	{/each}

	{#if stacks.length}
		<StackList {stacks} showMachines={several} />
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
		{#each standalone as { machine, listing } (machine.id)}
			{#if several}
				<h3>{machine.name}</h3>
			{/if}
			<ContainerList
				containers={listing.standalone}
				onchanged={docker.refresh}
				machine={machine.id}
			/>
		{/each}
	{/if}
</Shell>

<style>
	.title {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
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
		font-size: 2rem;
		font-weight: 600;
		line-height: 1.15;
		letter-spacing: -0.02em;
	}

	h2 {
		margin-top: 3rem;
		font-size: 1.375rem;
		font-weight: 600;
	}

	h3 {
		margin: var(--space-4) 0 var(--space-2);
		font-size: 1.125rem;
		font-weight: 600;
	}

	p {
		margin: var(--space-1) 0 var(--space-3);
		color: var(--color-muted);
	}

	.notice {
		color: var(--color-watch);
	}
</style>
