<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';

	interface Props extends HTMLInputAttributes {
		label: string;
		hint?: string;
		error?: string;
		value: string;
		input?: HTMLInputElement;
	}

	let {
		label,
		hint,
		error,
		value = $bindable(),
		input = $bindable(),
		...attributes
	}: Props = $props();

	const id = $props.id();
</script>

<div class="field">
	<label for={id}>{label}</label>
	<input
		{...attributes}
		{id}
		aria-invalid={error ? 'true' : undefined}
		aria-describedby={error || hint ? `${id}-note` : undefined}
		bind:value
		bind:this={input}
	/>
	{#if error}
		<p id="{id}-note" class="error" role="alert">{error}</p>
	{:else if hint}
		<p id="{id}-note" class="hint">{hint}</p>
	{/if}
</div>

<style>
	.field {
		display: grid;
		gap: 0.375rem;
	}

	label {
		font-weight: 500;
	}

	input {
		width: 100%;
		height: 2.75rem;
		padding: 0 0.75rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: var(--color-bg);
	}

	input[aria-invalid] {
		border-color: var(--color-fault);
	}

	p {
		font-size: 0.875rem;
	}

	.hint {
		color: var(--color-muted);
	}

	.error {
		color: var(--color-fault);
	}
</style>
