<script lang="ts">
	import ContainerList from '#lib/components/ContainerList.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import StackList from '#lib/components/StackList.svelte';
	import { link } from '#lib/machine.ts';
	import { watchStacks } from '#lib/stacks.svelte.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const docker = watchStacks();
</script>

<svelte:head>
	<title>Stacks | Cale</title>
</svelte:head>

<Shell username={data.user.username} problem={docker.problem} onretry={docker.refresh}>
	<div class="title">
		<h1>Stacks</h1>
		<a href={link('/new-stack')}>New stack</a>
	</div>

	{#if docker.listing}
		{@const { stacks, standalone } = docker.listing}
		{#if stacks.length}
			<p>Open a stack to see its containers and edit its files.</p>
			<StackList {stacks} />
		{:else}
			<p>
				No stacks yet. Create one here, or start one with <code>docker compose up -d</code> and it shows
				up.
			</p>
		{/if}

		{#if standalone.length}
			<h2>Other containers</h2>
			<p>Started without a compose file.</p>
			<ContainerList containers={standalone} onchanged={docker.refresh} />
		{/if}
	{:else if !docker.problem}
		<p>Loading stacks...</p>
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

	p {
		margin: var(--space-1) 0 var(--space-3);
		color: var(--color-muted);
	}
</style>
