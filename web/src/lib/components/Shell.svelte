<!-- Frame shared by every page once logged in. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import ActivityBar from './ActivityBar.svelte';
	import CommandPalette from './CommandPalette.svelte';
	import Header from './Header.svelte';

	interface Props {
		username: string;
		/** Shown above the page when not empty. */
		problem: string;
		onretry: () => void;
		children: Snippet;
	}

	let { username, problem, onretry, children }: Props = $props();

	let searching = $state(false);

	function onkeydown(event: KeyboardEvent) {
		if (!(event.ctrlKey || event.metaKey) || event.shiftKey || event.altKey) return;
		if (event.key.toLowerCase() !== 'k') return;
		// Otherwise the browser or the file editor would use it.
		event.preventDefault();
		event.stopPropagation();
		searching = true;
	}
</script>

<svelte:window onkeydowncapture={onkeydown} />

<Header {username} onsearch={() => (searching = true)} />

{#if searching}
	<CommandPalette onclose={() => (searching = false)} />
{/if}

{#if problem}
	<div class="problem" role="alert">
		<p>{problem}</p>
		<button onclick={onretry}>Retry</button>
	</div>
{/if}

<main>{@render children()}</main>

<ActivityBar />

<style>
	.problem {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-2) 1.25rem;
		border-bottom: 1px solid var(--color-line);
		color: var(--color-fault);
	}

	button {
		min-height: 2.25rem;
		padding: 0 0.875rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: none;
		color: var(--color-ink);
		cursor: pointer;
	}

	button:hover {
		background: var(--color-zinc);
	}

	main {
		max-width: 80rem;
		/* Keeps the activity bar at the bottom of the window on short pages. */
		min-height: calc(100dvh - 3.25rem);
		margin: 0 auto;
		padding: 1.25rem 1.25rem 4rem;
	}
</style>
