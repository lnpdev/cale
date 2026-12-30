<!-- Name of the machine the page is about, hidden when there is only one. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { getAgents } from '#lib/api.ts';
	import { currentMachine, withAgents, type Machine } from '#lib/machine.ts';
	import MachineTag from './MachineTag.svelte';

	let machines = $state.raw<Machine[]>([]);
	const machine = $derived(machines.find(({ id }) => id === currentMachine()));

	onMount(() => {
		// The page itself reports when the server is down.
		getAgents().then(
			(agents) => (machines = withAgents(agents)),
			() => {}
		);
	});
</script>

{#if machine && machines.length > 1}
	<MachineTag name={machine.name} />
{/if}
