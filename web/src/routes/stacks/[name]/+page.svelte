<script lang="ts">
	import { getComposeFiles, getEnvFile, saveComposeFile, saveEnvFile } from '#lib/api.ts';
	import ContainerList from '#lib/components/ContainerList.svelte';
	import FileEditor from '#lib/components/FileEditor.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import { watchStacks } from '#lib/stacks.svelte.ts';
	import type { PageProps } from './$types';

	const TABS = [
		{ id: 'containers', label: 'Containers' },
		{ id: 'compose', label: 'Compose file' },
		{ id: 'env', label: 'Environment (.env)' }
	] as const;

	type Tab = (typeof TABS)[number]['id'];

	let { data }: PageProps = $props();

	const docker = watchStacks();
	const name = $derived(data.name);
	const containers = $derived(
		docker.listing?.stacks.find((stack) => stack.name === name)?.containers ?? []
	);

	let tab = $state<Tab>('containers');
	// Files are fetched when their tab is first opened, .env files often hold secrets.
	let opened = $state<Tab[]>([]);

	function open(id: Tab) {
		tab = id;
		if (!opened.includes(id)) opened.push(id);
	}

	async function reloadCompose(path: string) {
		const files = await getComposeFiles(name);
		return files.find((file) => file.path === path)?.content ?? null;
	}
</script>

<svelte:head>
	<title>{name} | Cale</title>
</svelte:head>

<Shell username={data.user.username} problem={docker.problem} onretry={docker.refresh}>
	<a href="/">
		<svg viewBox="0 0 12 12" aria-hidden="true">
			<path d="M8 1 3 6 8 11" fill="none" stroke="currentColor" stroke-width="2" />
		</svg>
		All stacks
	</a>
	<h1>{name}</h1>

	<div class="tabs">
		{#each TABS as { id, label } (id)}
			<button aria-pressed={tab === id} onclick={() => open(id)}>{label}</button>
		{/each}
	</div>

	{#if tab === 'containers'}
		{#if containers.length}
			<ContainerList {containers} />
		{:else if docker.listing}
			<p>This stack has no containers. It may have been removed.</p>
		{:else if !docker.problem}
			<p>Loading containers...</p>
		{/if}
	{/if}

	<!-- Hidden rather than removed, to keep unsaved changes when switching tabs. -->
	{#if opened.includes('compose')}
		<div class="files" hidden={tab !== 'compose'}>
			{#await getComposeFiles(name)}
				<p>Loading compose file...</p>
			{:then files}
				{#each files as file (file.path)}
					<FileEditor
						yaml
						path={file.path}
						content={file.content}
						save={(content, previous) => saveComposeFile(name, file.path, content, previous)}
						reload={() => reloadCompose(file.path)}
					/>
				{/each}
			{:catch error}
				<p class="error" role="alert">{error.message}</p>
			{/await}
		</div>
	{/if}

	{#if opened.includes('env')}
		<div hidden={tab !== 'env'}>
			{#await getEnvFile(name)}
				<p>Loading .env file...</p>
			{:then file}
				<FileEditor
					path={file.path}
					content={file.content}
					save={(content, previous) => saveEnvFile(name, content, previous)}
					reload={async () => (await getEnvFile(name)).content}
				/>
			{:catch error}
				<p class="error" role="alert">{error.message}</p>
			{/await}
		</div>
	{/if}
</Shell>

<style>
	a {
		display: inline-flex;
		align-items: center;
		gap: 0.375rem;
		margin-bottom: var(--space-2);
		color: var(--color-accent);
	}

	svg {
		width: 0.75rem;
	}

	h1 {
		font-size: 2rem;
		font-weight: 600;
		line-height: 1.15;
		letter-spacing: -0.02em;
		overflow-wrap: anywhere;
	}

	.tabs {
		display: flex;
		flex-wrap: wrap;
		margin: var(--space-3) 0 var(--space-4);
		border-bottom: 1px solid var(--color-line);
	}

	button {
		min-height: 2.75rem;
		padding: 0 1rem;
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

	.files:not([hidden]) {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5);
	}

	p {
		color: var(--color-muted);
	}

	.error {
		color: var(--color-fault);
		overflow-wrap: anywhere;
	}
</style>
