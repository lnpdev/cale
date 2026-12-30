<script lang="ts">
	import {
		getComposeFiles,
		getEnvFile,
		isActive,
		saveComposeFile,
		saveEnvFile
	} from '#lib/api.ts';
	import ContainerList from '#lib/components/ContainerList.svelte';
	import DeploymentPanel from '#lib/components/DeploymentPanel.svelte';
	import FileEditor from '#lib/components/FileEditor.svelte';
	import PendingRemoval from '#lib/components/PendingRemoval.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import { watchDeployment } from '#lib/deployment.svelte.ts';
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

	const deployment = watchDeployment(() => name, docker.refresh);

	/** Files with unsaved changes. Keys start with the id of their tab. */
	const unsaved = $state<Record<string, boolean>>({});
	const isUnsaved = (id: Tab) =>
		Object.entries(unsaved).some(([key, changed]) => changed && key.startsWith(id));

	function redeploy() {
		const incomplete = TABS.some(({ id }) => isUnsaved(id));
		if (incomplete && !confirm('Your unsaved changes will not be applied. Redeploy anyway?')) return;
		deployment.run('deploy');
	}

	let removing = $state(false);
	const locked = $derived(deployment.busy || removing || !containers.length);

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
	<div class="title">
		<h1>{name}</h1>
		<div class="actions">
			{#if containers.some(isActive)}
				<button onclick={() => deployment.run('stop')} disabled={locked}>Stop</button>
				<button onclick={() => deployment.run('restart')} disabled={locked}>Restart</button>
			{:else}
				<button onclick={() => deployment.run('start')} disabled={locked}>Start</button>
			{/if}
			<button onclick={redeploy} disabled={locked}>Redeploy</button>
			<button class="remove" onclick={() => (removing = true)} disabled={locked}>Remove</button>
		</div>
	</div>

	{#if removing}
		<PendingRemoval
			text="Removing {name}: its containers and networks. Volumes and files are kept."
			onundo={() => (removing = false)}
			onremove={() => {
				removing = false;
				deployment.run('remove');
			}}
		/>
	{/if}

	{#if deployment.current || deployment.error}
		<DeploymentPanel
			deployment={deployment.current}
			error={deployment.error}
			onclose={deployment.dismiss}
		/>
	{/if}

	<div class="tabs">
		{#each TABS as { id, label } (id)}
			<button class="tab" aria-pressed={tab === id} onclick={() => open(id)}>
				{label}{isUnsaved(id) ? ', unsaved' : ''}
			</button>
		{/each}
	</div>

	{#if tab === 'containers'}
		{#if containers.length}
			<ContainerList
				{containers}
				onchanged={docker.refresh}
				disabled={deployment.busy || removing}
			/>
		{:else if docker.listing}
			<p>
				This stack has no containers left. Run <code>docker compose up -d</code> in its folder to bring
				it back.
			</p>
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
						ondeploy={redeploy}
						deploying={deployment.busy}
						onchanged={(changed) => (unsaved[`compose ${file.path}`] = changed)}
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
					ondeploy={redeploy}
					deploying={deployment.busy}
					onchanged={(changed) => (unsaved.env = changed)}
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

	.title,
	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.title {
		justify-content: space-between;
	}

	.actions button {
		min-height: 2.5rem;
		padding: 0 1rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: none;
		cursor: pointer;
	}

	.actions button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	.actions .remove {
		color: var(--color-fault);
	}

	.tab {
		min-height: 2.75rem;
		padding: 0 1rem;
		border: 0;
		border-bottom: 3px solid transparent;
		background: none;
		cursor: pointer;
	}

	.actions button:hover,
	.tab:hover {
		background: var(--color-zinc);
	}

	.tab[aria-pressed='true'] {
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
