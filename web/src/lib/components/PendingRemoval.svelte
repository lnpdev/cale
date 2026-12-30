<!-- Leaves a moment to undo a removal. Leaving the page cancels it too. -->
<script lang="ts">
	import { onMount } from 'svelte';

	interface Props {
		/** What is about to be removed and what is kept. */
		text: string;
		onremove: () => void;
		onundo: () => void;
	}

	let { text, onremove, onundo }: Props = $props();

	const DELAY = 3000;

	onMount(() => {
		const timer = setTimeout(() => onremove(), DELAY);
		return () => clearTimeout(timer);
	});
</script>

<div role="alert">
	<p>{text}</p>
	<button onclick={onundo}>Undo</button>
</div>

<style>
	div {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		margin: var(--space-3) 0;
		padding: 0.5rem 1rem;
		border: 1px solid var(--color-fault);
		border-radius: var(--radius);
	}

	button {
		flex: none;
		min-height: 2.375rem;
		padding: 0 1rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: none;
		font-weight: 600;
		cursor: pointer;
	}

	button:hover {
		background: var(--color-zinc);
	}
</style>
