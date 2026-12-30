<script lang="ts">
	import { getHealth } from '#lib/api.ts';
</script>

<svelte:head>
	<title>Cale</title>
</svelte:head>

<main>
	<h1>Cale</h1>
	{#await getHealth()}
		<p>Connecting to the server...</p>
	{:then health}
		<p>Server {health.status}, version {health.version}</p>
	{:catch error}
		<p>Server unreachable: {error.message}</p>
	{/await}
</main>

<style>
	main {
		padding: var(--space-5);
	}
</style>
