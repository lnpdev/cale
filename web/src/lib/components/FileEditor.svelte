<script lang="ts">
	import { untrack } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import { ApiError } from '#lib/api.ts';
	import { staysOnPage } from '#lib/machine.ts';
	import CodeEditor from './CodeEditor.svelte';

	interface Props {
		path: string;
		/** `null` when the file does not exist yet. */
		content: string | null;
		yaml?: boolean;
		save: (content: string, previous: string | null) => Promise<void>;
		reload: () => Promise<string | null>;
		/** Tells whether there are unsaved changes. */
		onchanged: (changed: boolean) => void;
	}

	let { path, content, yaml = false, save, reload, onchanged }: Props = $props();

	/** Last known content of the file on disk. */
	let original = $state(untrack(() => content));
	let draft = $state(untrack(() => content ?? ''));
	/** Changing it recreates the editor with the current draft. */
	let revision = $state(0);

	let error = $state('');
	let conflict = $state(false);
	let saved = $state(false);
	let pending = $state(false);

	const changed = $derived(draft !== (original ?? ''));

	$effect(() => onchanged(changed));

	/** Returns whether it worked. */
	async function run(action: () => Promise<void>) {
		if (pending) return false;
		pending = true;
		error = '';
		conflict = saved = false;
		try {
			await action();
			return true;
		} catch (cause) {
			error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
			conflict = cause instanceof ApiError && cause.code === 'file_changed';
			return false;
		} finally {
			pending = false;
		}
	}

	/** Returns whether the file on disk is up to date. */
	export async function saveChanges(): Promise<boolean> {
		if (!changed) return true;
		return run(async () => {
			// Typing can go on while the request is pending.
			const content = draft;
			await save(content, original);
			original = content;
			saved = true;
		});
	}

	function discard() {
		draft = original ?? '';
		error = '';
		revision++;
	}

	const discardAndReload = () =>
		run(async () => {
			original = await reload();
			draft = original ?? '';
			revision++;
		});

	beforeNavigate((navigation) => {
		if (!changed || staysOnPage(navigation)) return;
		// When leaving the site, cancelling makes the browser ask by itself.
		if (navigation.type === 'leave' || !confirm(`Discard your unsaved changes to ${path}?`)) {
			navigation.cancel();
		}
	});
</script>

<section>
	<div class="bar">
		<h2>{path}</h2>
		<p role="status">
			{#if pending}
				Saving...
			{:else if changed}
				Unsaved changes
			{:else if saved}
				Saved
			{/if}
		</p>
		{#if conflict}
			<button onclick={discardAndReload} disabled={pending}>Discard mine and reload</button>
		{:else if changed}
			<button onclick={discard} disabled={pending}>Discard</button>
		{/if}
		<button onclick={saveChanges} disabled={!changed || pending} title="Ctrl+S">Save</button>
	</div>

	{#if error}
		<p class="error" role="alert">{error}</p>
	{:else if original === null}
		<p>This file does not exist yet. Write one <code>KEY=value</code> per line to create it.</p>
	{/if}

	{#key revision}
		<CodeEditor
			content={draft}
			label={path}
			{yaml}
			onchange={(content) => (draft = content)}
			onsave={saveChanges}
		/>
	{/key}
</section>

<style>
	section {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		align-content: start;
		gap: var(--space-2);
	}

	.bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	h2 {
		flex: 1 1 12rem;
		font-size: 1rem;
		font-weight: 400;
		overflow-wrap: anywhere;
	}

	.bar p {
		color: var(--color-muted);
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

	button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	.error {
		color: var(--color-fault);
		overflow-wrap: anywhere;
	}
</style>
