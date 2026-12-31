<!-- Replaces files Cale cannot read with new ones, made from the running containers. -->
<script lang="ts">
	import { beforeNavigate } from '$app/navigation';
	import { ApiError, generateFiles, saveGeneratedFiles, type GeneratedFiles } from '#lib/api.ts';
	import { staysOnPage } from '#lib/machine.ts';
	import CodeEditor from './CodeEditor.svelte';

	interface Props {
		stack: string;
		onsaved: () => void;
	}

	let { stack, onsaved }: Props = $props();

	let generated = $state.raw<GeneratedFiles>();
	let compose = $state('');
	let env = $state('');
	let pending = $state(false);
	let error = $state('');

	async function run(action: () => Promise<void>) {
		if (pending) return;
		pending = true;
		error = '';
		try {
			await action();
		} catch (cause) {
			error = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
		} finally {
			pending = false;
		}
	}

	const generate = () =>
		run(async () => {
			const files = await generateFiles(stack);
			({ compose, env } = files);
			generated = files;
		});

	function save() {
		if (!compose.trim()) return;
		run(async () => {
			await saveGeneratedFiles(stack, compose, env);
			generated = undefined;
			onsaved();
		});
	}

	beforeNavigate((navigation) => {
		if (!generated || staysOnPage(navigation)) return;
		// When leaving the site, cancelling makes the browser ask by itself.
		if (navigation.type === 'leave' || !confirm('Discard the generated files?')) {
			navigation.cancel();
		}
	});
</script>

<section>
	{#if generated}
		<h2>Generated files</h2>
		<p>
			Nothing is saved yet. Check these files, then save them: Cale writes them to a new folder and uses
			them for this stack. The original files are not touched, and the containers only change on the next
			deployment.
		</p>
		<p>
			If another tool such as Arcane or Portainer still manages this stack, stop deploying it from there.
			It would put its own version back.
		</p>

		{#if generated.warnings.length}
			<h3>To check</h3>
			<ul>
				{#each generated.warnings as warning, index (index)}
					<li>{warning}</li>
				{/each}
			</ul>
		{/if}

		<h3>Compose file</h3>
		<CodeEditor
			content={generated.compose}
			label="Generated compose file"
			yaml
			onchange={(content) => (compose = content)}
			onsave={save}
		/>
		<h3>Environment (.env)</h3>
		<CodeEditor
			content={generated.env}
			label="Generated environment"
			yaml={false}
			onchange={(content) => (env = content)}
			onsave={save}
		/>
	{:else}
		<p>
			Cale can also write new files from the running containers. You can check them before anything is
			saved.
		</p>
	{/if}

	{#if error}
		<p class="error" role="alert">{error}</p>
	{/if}

	<div class="actions">
		{#if generated}
			<button class="primary" onclick={save} disabled={pending || !compose.trim()}>
				{pending ? 'Saving...' : 'Save files'}
			</button>
			<button onclick={() => (generated = undefined)} disabled={pending}>Cancel</button>
		{:else}
			<button class="primary" onclick={generate} disabled={pending}>
				{pending ? 'Generating...' : 'Generate from containers'}
			</button>
		{/if}
	</div>
</section>

<style>
	section {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
	}

	h2 {
		font-size: 1.125rem;
		font-weight: 600;
	}

	h3 {
		margin-top: var(--space-2);
		font-size: 1rem;
		font-weight: 600;
	}

	p {
		max-width: 70ch;
		color: var(--color-muted);
	}

	ul {
		max-width: 70ch;
		padding-left: 1.25rem;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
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
