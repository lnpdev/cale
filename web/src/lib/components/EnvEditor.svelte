<script lang="ts">
	import { onMount } from 'svelte';
	import { ApiError, getEnvFile, saveEnvFile, type EnvFile } from '#lib/api.ts';

	let { stack }: { stack: string } = $props();

	let file = $state.raw<EnvFile>();
	let draft = $state('');
	let error = $state('');
	let conflict = $state(false);
	let saved = $state(false);
	let pending = $state(false);

	const changed = $derived(file !== undefined && draft !== (file.content ?? ''));

	function report(cause: unknown) {
		error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
		conflict = cause instanceof ApiError && cause.code === 'file_changed';
	}

	async function load() {
		error = '';
		conflict = saved = false;
		try {
			file = await getEnvFile(stack);
			draft = file.content ?? '';
		} catch (cause) {
			report(cause);
		}
	}

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (!file || !changed || pending) return;

		const content = draft;
		pending = true;
		error = '';
		conflict = saved = false;
		try {
			await saveEnvFile(stack, content, file.content);
			file = { path: file.path, content };
			saved = true;
		} catch (cause) {
			report(cause);
		} finally {
			pending = false;
		}
	}

	onMount(load);
</script>

{#if file}
	<form onsubmit={save}>
		<label for="env">{file.path}</label>
		{#if file.content === null}
			<p class="muted">This stack has no .env file yet. Write one below to create it.</p>
		{/if}
		<textarea
			id="env"
			rows="14"
			placeholder="KEY=value"
			spellcheck="false"
			autocapitalize="none"
			autocomplete="off"
			bind:value={draft}
		></textarea>
		<div class="actions">
			<button class="primary" disabled={!changed || pending}>
				{file.content === null ? 'Create .env' : 'Save .env'}
			</button>
			{#if conflict}
				<button type="button" onclick={load}>Discard my changes and reload</button>
			{/if}
			<p role="status">
				{#if saved && !changed}
					Saved. Run <code>docker compose up -d</code> to apply it.
				{/if}
			</p>
		</div>
		<p class="error" role="alert">{error}</p>
	</form>
{:else if error}
	<p class="error" role="alert">{error}</p>
	<button type="button" onclick={load}>Retry</button>
{:else}
	<p class="muted">Loading .env...</p>
{/if}

<style>
	form {
		display: grid;
		gap: var(--space-2);
	}

	label {
		overflow-wrap: anywhere;
	}

	textarea {
		width: 100%;
		padding: var(--space-3);
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: var(--color-bg);
		font-family: var(--font-mono);
		font-size: 0.875rem;
		line-height: 1.6;
		white-space: pre;
		resize: vertical;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-3);
	}

	button {
		min-height: 2.375rem;
		padding: 0 1rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: none;
		cursor: pointer;
	}

	button:hover {
		background: var(--color-zinc);
	}

	.primary {
		border-color: transparent;
		background: var(--color-accent);
		color: var(--color-on-accent);
		font-weight: 600;
	}

	.primary:hover {
		background: var(--color-accent-hover);
	}

	button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	.muted {
		color: var(--color-muted);
	}

	.error {
		color: var(--color-fault);
		overflow-wrap: anywhere;
	}
</style>
