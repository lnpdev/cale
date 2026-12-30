<!-- Switches between machines, hidden when there is only one. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { getAgents, type Agent } from '#lib/api.ts';
	import { currentMachine, linkTo } from '#lib/machine.ts';

	let agents = $state.raw<Agent[]>([]);
	const current = $derived(currentMachine());
	const known = $derived(current === 'local' || agents.some(({ id }) => String(id) === current));

	onMount(() => {
		// Only a shortcut, the page itself reports when the server is down.
		getAgents().then(
			(latest) => (agents = latest),
			() => {}
		);
	});

	async function change(select: HTMLSelectElement) {
		await goto(linkTo(select.value, '/'));
		// The page may have asked to stay.
		select.value = currentMachine();
	}
</script>

{#if agents.length || !known}
	<select aria-label="Machine" value={current} onchange={(event) => change(event.currentTarget)}>
		<option value="local">Main machine</option>
		{#each agents as { id, name, connected } (id)}
			<option value={String(id)}>{name}{connected ? '' : ' (offline)'}</option>
		{/each}
		{#if !known}
			<option value={current}>Unknown machine</option>
		{/if}
	</select>
{/if}

<style>
	select {
		min-height: 2.25rem;
		max-width: 14rem;
		padding: 0 0.5rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: var(--color-bg);
		color: inherit;
		font: inherit;
	}
</style>
