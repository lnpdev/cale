<!-- Title of a page, with a link to the page above it. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { link, listLink } from '#lib/machine.ts';
	import CurrentMachine from './CurrentMachine.svelte';

	interface Props {
		title: string;
		/** Address and name of the page above, the list of stacks by default. */
		back?: { href: string; label: string };
		/** For pages about something on a machine. */
		showMachine?: boolean;
		/** Buttons on the right. */
		children?: Snippet;
	}

	let { title, back, showMachine = false, children }: Props = $props();
</script>

<a href={back ? link(back.href) : listLink()}>
	<svg viewBox="0 0 12 12" aria-hidden="true">
		<path d="M8 1 3 6 8 11" fill="none" stroke="currentColor" stroke-width="2" />
	</svg>
	{back?.label ?? 'All stacks'}
</a>
<div class="title">
	<div class="name">
		<h1>{title}</h1>
		{#if showMachine}
			<CurrentMachine />
		{/if}
	</div>
	{@render children?.()}
</div>

<style>
	a {
		display: inline-flex;
		align-items: center;
		gap: 0.375rem;
		margin-bottom: var(--space-2);
		color: var(--color-accent);
	}

	svg {
		width: 0.75rem;
	}

	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		margin-bottom: var(--space-3);
	}

	.name {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-3);
		min-width: 0;
	}

	h1 {
		font-size: 2rem;
		font-weight: 600;
		line-height: 1.15;
		letter-spacing: -0.02em;
		overflow-wrap: anywhere;
	}
</style>
