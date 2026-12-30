<script lang="ts">
	import type { HistoryEntry } from '#lib/api.ts';
	import StateLabel from './StateLabel.svelte';

	let { status }: { status: HistoryEntry['status'] } = $props();
</script>

{#if status === 'succeeded'}
	<StateLabel state="running" text="Succeeded" />
{:else if status === 'failed'}
	<StateLabel state="failed" />
{:else if status === 'interrupted'}
	<StateLabel state="stopped" text="Interrupted" />
{:else}
	In progress...
{/if}
