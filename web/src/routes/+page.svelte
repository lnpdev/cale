<script lang="ts">
	import { goto } from '$app/navigation';
	import { getHealth, logout } from '#lib/api.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	async function leave() {
		await logout();
		await goto('/login');
	}
</script>

<svelte:head>
	<title>Cale</title>
</svelte:head>

<!-- Temporary: replaced by the containers page. -->
<main>
	<h1>Cale</h1>
	<p>Logged in as {data.user.username}</p>
	{#await getHealth()}
		<p>Connecting to the server...</p>
	{:then health}
		<p>Server {health.status}, version {health.version}</p>
	{:catch error}
		<p>Server unreachable: {error.message}</p>
	{/await}
	<button onclick={leave}>Log out</button>
</main>

<style>
	main {
		padding: var(--space-5);
	}

	button {
		margin-top: var(--space-3);
		padding: var(--space-2) var(--space-3);
	}
</style>
