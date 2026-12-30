<script lang="ts">
	import type { Snippet } from 'svelte';
	import { goto } from '$app/navigation';
	import { logout } from '#lib/api.ts';
	import Mark from './Mark.svelte';

	let { username, filter }: { username: string; filter?: Snippet } = $props();

	async function leave() {
		await logout();
		await goto('/login');
	}
</script>

<header>
	<a class="home" href="/"><span class="mark"><Mark /></span>Cale</a>
	{@render filter?.()}
	<a class="page" href="/machines">Machines</a>
	<a class="page" href="/account">{username}</a>
	<button onclick={leave}>Log out</button>
</header>

<style>
	header {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-2) 1.25rem;
		background: var(--color-zinc);
	}

	.page {
		color: inherit;
	}

	.home {
		display: flex;
		align-items: center;
		gap: 0.5625rem;
		margin-right: auto;
		color: inherit;
		font-size: 1.25rem;
		font-weight: 700;
		letter-spacing: -0.03em;
		text-decoration: none;
	}

	.mark {
		width: 1.625rem;
	}

	button {
		min-height: 2.25rem;
		padding: 0 0.75rem;
		border: 0;
		border-radius: var(--radius);
		background: none;
		cursor: pointer;
	}

	button:hover {
		background: var(--color-line);
	}
</style>
