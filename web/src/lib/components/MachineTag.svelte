<!-- Tells which machine something is on. -->
<script lang="ts">
	let { name }: { name: string } = $props();
</script>

<span title="Machine: {name}">{name}</span>

<style>
	span {
		justify-self: start;
		overflow: hidden;
		max-width: 100%;
		padding: 0.125rem 0.5rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		font-size: 0.875rem;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
