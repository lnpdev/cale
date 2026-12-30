<script lang="ts">
	import '@fontsource-variable/atkinson-hyperlegible-next';
	import '#lib/styles/reset.css';
	import '#lib/styles/tokens.css';
	import favicon from '#lib/assets/favicon.svg';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

{@render children()}
