<!-- Title of a page, with a link to the page above it. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { link } from '#lib/machine.ts';

	interface Props {
		title: string;
		/** Address and name of the page above. */
		back: { href: string; label: string };
		/** Buttons on the right. */
		children?: Snippet;
	}

	let { title, back, children }: Props = $props();
</script>

<a href={link(back.href)}>
	<svg viewBox="0 0 12 12" aria-hidden="true">
		<path d="M8 1 3 6 8 11" fill="none" stroke="currentColor" stroke-width="2" />
	</svg>
	{back.label}
</a>
<div class="title">
	<h1>{title}</h1>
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

	h1 {
		font-size: 2rem;
		font-weight: 600;
		line-height: 1.15;
		letter-spacing: -0.02em;
		overflow-wrap: anywhere;
	}
</style>
