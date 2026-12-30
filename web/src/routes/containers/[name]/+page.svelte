<script lang="ts">
	import ContainerList from '#lib/components/ContainerList.svelte';
	import LogView from '#lib/components/LogView.svelte';
	import PageTitle from '#lib/components/PageTitle.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import { watchStacks } from '#lib/stacks.svelte.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const docker = watchStacks();
	const name = $derived(data.name);
	const stack = $derived(
		docker.listing?.stacks.find(({ containers }) => containers.some((c) => c.name === name))
	);
	const container = $derived(
		(stack?.containers ?? docker.listing?.standalone)?.find((c) => c.name === name)
	);
	const back = $derived(
		stack
			? { href: `/stacks/${encodeURIComponent(stack.name)}`, label: stack.name }
			: { href: '/', label: 'All stacks' }
	);
</script>

<svelte:head>
	<title>{name} | Cale</title>
</svelte:head>

<Shell username={data.user.username} problem={docker.problem} onretry={docker.refresh}>
	<PageTitle title={name} {back} />

	{#if container}
		<ContainerList containers={[container]} onchanged={docker.refresh} logLinks={false} />
	{:else if docker.listing}
		<p>This container does not exist anymore.</p>
	{/if}

	{#key name}
		<LogView container={name} />
	{/key}
</Shell>

<style>
	p {
		color: var(--color-muted);
	}
</style>
