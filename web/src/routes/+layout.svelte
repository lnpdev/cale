<script lang="ts">
	import '@fontsource-variable/atkinson-hyperlegible-next';
	import '#lib/styles/reset.css';
	import '#lib/styles/tokens.css';
	import { page } from '$app/state';
	import favicon from '#lib/assets/favicon.svg';
	import { currentMachine } from '#lib/machine.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

<!--
	Starts over on another machine or stack. Nothing from the previous one may stay on screen, and a
	removal waiting for its undo delay must never apply to the next one.
-->
{#key `${currentMachine()} ${page.url.pathname}`}
	{@render children()}
{/key}
