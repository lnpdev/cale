<script lang="ts">
	import { getComposeFiles } from '#lib/api.ts';
	import EnvEditor from './EnvEditor.svelte';
	import YamlView from './YamlView.svelte';

	let { name }: { name: string } = $props();

	let view = $state<'compose' | 'env'>('compose');
	// The .env file often holds secrets, so it is only fetched once asked for.
	let envOpened = $state(false);

	function openEnv() {
		envOpened = true;
		view = 'env';
	}
</script>

<h1>{name}</h1>

<div class="views">
	<button aria-pressed={view === 'compose'} onclick={() => (view = 'compose')}>Compose file</button>
	<button aria-pressed={view === 'env'} onclick={openEnv}>.env</button>
</div>

<div hidden={view !== 'compose'}>
	{#await getComposeFiles(name)}
		<p class="muted">Loading compose file...</p>
	{:then files}
		{#each files as file (file.path)}
			<section>
				<h2>{file.path}</h2>
				<YamlView content={file.content} />
			</section>
		{/each}
	{:catch error}
		<p class="error" role="alert">{error.message}</p>
	{/await}
</div>

<!-- Hidden rather than removed, to keep unsaved changes when switching views. -->
{#if envOpened}
	<div hidden={view !== 'env'}><EnvEditor stack={name} /></div>
{/if}

<style>
	h1 {
		font-size: 2rem;
		font-weight: 600;
		line-height: 1.15;
		letter-spacing: -0.02em;
		overflow-wrap: anywhere;
	}

	.views {
		display: flex;
		gap: var(--space-1);
		margin: var(--space-3) 0 var(--space-4);
		border-bottom: 1px solid var(--color-line);
	}

	button {
		min-height: 2.5rem;
		padding: 0 0.75rem;
		border: 0;
		border-bottom: 3px solid transparent;
		background: none;
		cursor: pointer;
	}

	button:hover {
		background: var(--color-zinc);
	}

	button[aria-pressed='true'] {
		border-bottom-color: var(--color-accent);
		font-weight: 600;
	}

	section + section {
		margin-top: var(--space-4);
	}

	h2 {
		margin-bottom: var(--space-2);
		font-size: 1rem;
		font-weight: 400;
		overflow-wrap: anywhere;
	}

	.muted {
		color: var(--color-muted);
	}

	.error {
		color: var(--color-fault);
		overflow-wrap: anywhere;
	}
</style>
