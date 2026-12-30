<!-- Filters the list of stacks by machine, hidden when there is only one. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { currentFilter, listLink, type Machine } from '#lib/machine.ts';

	let { machines }: { machines: Machine[] } = $props();

	const ALL = 'all';

	const filter = $derived(currentFilter());
	const known = $derived(filter === null || machines.some(({ id }) => id === filter));

	async function change(select: HTMLSelectElement) {
		await goto(listLink(select.value === ALL ? null : select.value));
		select.focus();
	}
</script>

{#if machines.length > 1 || (machines.length && !known)}
	<select
		aria-label="Filter by machine"
		value={filter ?? ALL}
		onchange={(event) => change(event.currentTarget)}
	>
		<option value={ALL}>All machines</option>
		{#each machines as { id, name, connected } (id)}
			<option value={id}>{name}{connected ? '' : ' (offline)'}</option>
		{/each}
		{#if filter !== null && !known}
			<option value={filter}>Unknown machine</option>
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
