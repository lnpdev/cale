<script lang="ts">
	import { tick, untrack } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import { ApiError } from '#lib/api.ts';
	import CodeEditor from './CodeEditor.svelte';

	interface Props {
		path: string;
		/** `null` when the file does not exist yet. */
		content: string | null;
		yaml?: boolean;
		save: (content: string, previous: string | null) => Promise<void>;
		reload: () => Promise<string | null>;
		/** Called after a save, when asked to redeploy too. */
		ondeploy: () => void;
		/** True while the stack is being redeployed. */
		deploying: boolean;
		/** Tells whether there are unsaved changes. */
		onchanged: (changed: boolean) => void;
	}

	let {
		path,
		content,
		yaml = false,
		save,
		reload,
		ondeploy,
		deploying,
		onchanged
	}: Props = $props();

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

	async function run(action: () => Promise<void>) {
		if (pending) return;
		pending = true;
		error = '';
		conflict = saved = false;
		try {
			await action();
		} catch (cause) {
			error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
			conflict = cause instanceof ApiError && cause.code === 'file_changed';
		} finally {
			pending = false;
		}
	}

	function submit(deploy = false) {
		if (!changed) return;
		run(async () => {
			// Typing can go on while the request is pending.
			const content = draft;
			await save(content, original);
			original = content;
			saved = true;
			if (deploy) {
				// Lets `onchanged` report the save first.
				await tick();
				ondeploy();
			}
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

	beforeNavigate(({ type, cancel }) => {
		if (!changed) return;
		// When leaving the site, cancelling makes the browser ask by itself.
		if (type === 'leave' || !confirm(`Discard your unsaved changes to ${path}?`)) cancel();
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
		<button onclick={() => submit()} disabled={!changed || pending}>Save</button>
		<button
			class="primary"
			onclick={() => submit(true)}
			disabled={!changed || pending || deploying}
		>
			Save and redeploy
		</button>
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
			onsave={() => submit()}
		/>
	{/key}
</section>

<style>
	section {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
	}

	.bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	h2 {
		flex: 1 1 16rem;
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

	.error {
		color: var(--color-fault);
		overflow-wrap: anywhere;
	}
</style>
