<!-- Holds the actions that should not be clicked by mistake. -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		label: string;
		/** Buttons, any click on them closes the menu. */
		children: Snippet;
	}

	let { label, children }: Props = $props();

	let open = $state(false);
	let menu: HTMLDetailsElement;
	let summary: HTMLElement;

	function onclick({ target }: MouseEvent) {
		// The summary opens and closes it by itself.
		if (!summary.contains(target as Node)) open = false;
	}

	function onfocusout({ relatedTarget }: FocusEvent) {
		// Empty when the click lands on something that cannot be focused, `onclick` handles it.
		if (relatedTarget && !menu.contains(relatedTarget as Node)) open = false;
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.key !== 'Escape' || !open) return;
		open = false;
		summary.focus();
	}
</script>

<svelte:window {onclick} {onkeydown} />

<details bind:this={menu} bind:open {onfocusout}>
	<summary bind:this={summary} aria-label={label} title={label}>
		<svg viewBox="0 0 16 4" aria-hidden="true">
			<path d="M0 0H4V4H0ZM6 0H10V4H6ZM12 0H16V4H12Z" fill="currentColor" />
		</svg>
	</summary>
	<div class="items">{@render children()}</div>
</details>

<style>
	details {
		position: relative;
	}

	summary {
		display: grid;
		place-items: center;
		width: 2.375rem;
		height: 2.375rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		list-style: none;
		cursor: pointer;
	}

	summary::-webkit-details-marker {
		display: none;
	}

	summary:hover {
		background: var(--color-zinc);
	}

	svg {
		width: 0.875rem;
	}

	.items {
		position: absolute;
		top: calc(100% + 0.25rem);
		right: 0;
		z-index: 3;
		min-width: 10rem;
		padding: 0.25rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: var(--color-bg);
	}
</style>
