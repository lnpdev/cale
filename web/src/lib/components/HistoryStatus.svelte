<script lang="ts">
	import type { HistoryEntry } from '#lib/api.ts';
	import StateLabel from './StateLabel.svelte';

	let { entry }: { entry: HistoryEntry } = $props();
</script>

{#if entry.action === 'save'}
	Not deployed
{:else if entry.status === 'succeeded'}
	<StateLabel state="running" text="Succeeded" />
{:else if entry.status === 'failed'}
	<StateLabel state="failed" />
{:else if entry.status === 'interrupted'}
	<StateLabel state="stopped" text="Interrupted" />
{:else}
	In progress...
{/if}
