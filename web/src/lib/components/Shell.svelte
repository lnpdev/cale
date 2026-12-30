<!-- Frame shared by every page once logged in. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import Header from './Header.svelte';

	interface Props {
		username: string;
		/** Shown above the page when not empty. */
		problem: string;
		onretry: () => void;
		/** Shown in the header. */
		filter?: Snippet;
		children: Snippet;
	}

	let { username, problem, onretry, filter, children }: Props = $props();
</script>

<Header {username} {filter} />

{#if problem}
	<div class="problem" role="alert">
		<p>{problem}</p>
		<button onclick={onretry}>Retry</button>
	</div>
{/if}

<main>{@render children()}</main>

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
		max-width: 72rem;
		margin: 0 auto;
		padding: 2rem 1.25rem 4rem;
	}
</style>
