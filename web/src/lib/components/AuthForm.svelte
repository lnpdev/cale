<!-- Full page form shared by the login and register pages. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import Mark from './Mark.svelte';

	interface Props {
		title: string;
		description?: string;
		submitLabel: string;
		pendingLabel: string;
		pending: boolean;
		error: string;
		/** Link to the other page, shown under the submit button. */
		alternative?: { label: string; href: string };
		onsubmit: () => void;
		children: Snippet;
	}

	let {
		title,
		description,
		submitLabel,
		pendingLabel,
		pending,
		error,
		alternative,
		onsubmit,
		children
	}: Props = $props();

	function submit(event: SubmitEvent) {
		event.preventDefault();
		if (!pending) onsubmit();
	}
</script>

<div class="page">
	<div class="brand">
		<div class="mark"><Mark /></div>
	</div>

	<main>
		<form onsubmit={submit}>
			<header>
				<h1>{title}</h1>
				{#if description}<p>{description}</p>{/if}
			</header>

			{@render children()}

			<p class="error" role="alert">{error}</p>
			<div class="actions">
				<button disabled={pending}>{pending ? pendingLabel : submitLabel}</button>
				{#if alternative}<a href={alternative.href}>{alternative.label}</a>{/if}
			</div>
		</form>
	</main>
</div>

<style>
	.page {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		min-height: 100dvh;
	}

	.brand {
		display: flex;
		align-items: end;
		padding: 3rem;
		background: var(--color-zinc);
	}

	.mark {
		width: min(100%, 25rem);
	}

	main {
		display: flex;
		align-items: end;
		justify-content: center;
		padding: 3rem var(--space-4);
	}

	form {
		display: grid;
		gap: 1.125rem;
		width: min(100%, 21.25rem);
	}

	header {
		display: grid;
		gap: var(--space-2);
		margin-bottom: var(--space-2);
	}

	header p {
		color: var(--color-muted);
	}

	h1 {
		font-size: 2rem;
		font-weight: 600;
		line-height: 1.15;
		letter-spacing: -0.02em;
	}

	/* Keeps its height when empty, so the form does not jump when an error shows up. */
	.error {
		min-height: 1.5rem;
		margin-top: -0.75rem;
		color: var(--color-fault);
	}

	.actions {
		display: grid;
		gap: 0.625rem;
	}

	button,
	a {
		display: grid;
		place-items: center;
		height: 2.75rem;
		border-radius: var(--radius);
		font-weight: 600;
	}

	button {
		border: 0;
		background: var(--color-accent);
		color: var(--color-on-accent);
		cursor: pointer;
	}

	a {
		border: 1px solid var(--color-edge);
		color: var(--color-ink);
		text-decoration: none;
	}

	a:hover {
		background: var(--color-zinc);
	}

	button:hover {
		background: var(--color-accent-hover);
	}

	button:disabled {
		opacity: 0.7;
		cursor: default;
	}

	@media (max-width: 45rem) {
		.page {
			grid-template-columns: minmax(0, 1fr);
			grid-template-rows: auto 1fr;
		}

		.brand {
			padding: var(--space-4);
		}

		.mark {
			width: 6rem;
		}

		main {
			align-items: start;
			padding-block: var(--space-5);
		}
	}
</style>
