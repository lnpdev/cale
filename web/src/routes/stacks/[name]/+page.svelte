<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import {
		ApiError,
		forgetStack,
		getComposeFiles,
		getEnvFile,
		isActive,
		saveComposeFile,
		saveEnvFile
	} from '#lib/api.ts';
	import ContainerList from '#lib/components/ContainerList.svelte';
	import DeploymentPanel from '#lib/components/DeploymentPanel.svelte';
	import FileEditor from '#lib/components/FileEditor.svelte';
	import GenerateFiles from '#lib/components/GenerateFiles.svelte';
	import HistoryList from '#lib/components/HistoryList.svelte';
	import PageTitle from '#lib/components/PageTitle.svelte';
	import PendingRemoval from '#lib/components/PendingRemoval.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import UnusedVolumes from '#lib/components/UnusedVolumes.svelte';
	import { watchDeployment } from '#lib/deployment.svelte.ts';
	import { link } from '#lib/machine.ts';
	import { watchStacks } from '#lib/stacks.svelte.ts';
	import type { PageProps } from './$types';

	const TABS = [
		{ id: 'containers', label: 'Containers' },
		{ id: 'compose', label: 'Compose file' },
		{ id: 'env', label: 'Environment (.env)' },
		{ id: 'history', label: 'History' }
	] as const;

	type Tab = (typeof TABS)[number]['id'];

	let { data }: PageProps = $props();

	const docker = watchStacks();
	const name = $derived(data.name);
	const stack = $derived(docker.listing?.stacks.find((stack) => stack.name === name));
	const containers = $derived(stack?.containers ?? []);

	const deployment = watchDeployment(() => name, docker.refresh);

	/** Files with unsaved changes. Keys start with the id of their tab. */
	const unsaved = $state<Record<string, boolean>>({});
	const isUnsaved = (id: Tab) =>
		Object.entries(unsaved).some(([key, changed]) => changed && key.startsWith(id));

	function deploy(action: 'deploy' | 'update' = 'deploy') {
		const incomplete = TABS.some(({ id }) => isUnsaved(id));
		if (incomplete && !confirm('Your unsaved changes will not be applied. Deploy anyway?')) return;
		deployment.run(action);
	}

	let removing = $state(false);
	const locked = $derived(deployment.busy || removing);

	let forgetError = $state('');

	async function forget() {
		forgetError = '';
		try {
			await forgetStack(name);
			await goto(link('/'));
		} catch (cause) {
			forgetError = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
		}
	}

	// The page of a past deployment links back to the history.
	let tab = $state<Tab>(
		page.url.searchParams.get('tab') === 'history' ? 'history' : 'containers'
	);
	// Files are fetched when their tab is first opened, .env files often hold secrets.
	let opened = $state<Tab[]>([]);

	function open(id: Tab) {
		tab = id;
		if (!opened.includes(id)) opened.push(id);
	}

	/** Changing it loads the files again, once new ones were generated. */
	let filesRevision = $state(0);

	const canGenerate = (error: unknown) =>
		containers.length > 0 &&
		error instanceof ApiError &&
		['file_unavailable', 'file_not_mounted', 'not_found'].includes(error.code);

	async function reloadCompose(path: string) {
		const files = await getComposeFiles(name);
		return files.find((file) => file.path === path)?.content ?? null;
	}
</script>

<svelte:head>
	<title>{name} | Cale</title>
</svelte:head>

<Shell username={data.user.username} problem={docker.problem} onretry={docker.refresh}>
	<PageTitle title={name} back={{ href: '/', label: 'All stacks' }}>
		<div class="actions">
			{#if containers.length}
				{#if containers.some(isActive)}
					<button onclick={() => deployment.run('stop')} disabled={locked}>Stop</button>
					<button onclick={() => deployment.run('restart')} disabled={locked}>Restart</button>
				{:else}
					<button onclick={() => deployment.run('start')} disabled={locked}>Start</button>
				{/if}
				<button onclick={() => deploy()} disabled={locked}>Redeploy</button>
				<button onclick={() => deploy('update')} disabled={locked}>Pull and redeploy</button>
				<button class="remove" onclick={() => (removing = true)} disabled={locked}>Remove</button>
			{:else if stack}
				<button onclick={() => deploy()} disabled={locked}>Deploy</button>
				<button onclick={forget} disabled={locked}>Forget</button>
			{/if}
		</div>
	</PageTitle>

	{#if forgetError}
		<p class="error" role="alert">{forgetError}</p>
	{/if}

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
			stack={name}
			deployment={deployment.current}
			error={deployment.error}
			onclose={deployment.dismiss}
		/>
	{/if}

	{#if stack}
		<UnusedVolumes stack={name} deploying={locked} containerCount={containers.length} />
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
		{:else if stack}
			<p>
				This stack is not deployed. Deploy it to create its containers, or forget it to take it off the
				list and delete its history. Its files are kept either way.
			</p>
		{:else if docker.listing}
			<p>Cale does not know this stack.</p>
		{:else if !docker.problem}
			<p>Loading containers...</p>
		{/if}
	{/if}

	{#if tab === 'history'}
		<HistoryList stack={name} deploying={deployment.busy} />
	{/if}

	<!-- Hidden rather than removed, to keep unsaved changes when switching tabs. -->
	{#if opened.includes('compose')}
		<div class="files" hidden={tab !== 'compose'}>
			{#key filesRevision}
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
							ondeploy={() => deploy()}
							deploying={deployment.busy}
							onchanged={(changed) => (unsaved[`compose ${file.path}`] = changed)}
						/>
					{/each}
				{:catch error}
					<p class="error" role="alert">{error.message}</p>
					{#if canGenerate(error)}
						<GenerateFiles stack={name} onsaved={() => filesRevision++} />
					{/if}
				{/await}
			{/key}
		</div>
	{/if}

	{#if opened.includes('env')}
		<div hidden={tab !== 'env'}>
			{#key filesRevision}
				{#await getEnvFile(name)}
					<p>Loading .env file...</p>
				{:then file}
					<FileEditor
						path={file.path}
						content={file.content}
						save={(content, previous) => saveEnvFile(name, content, previous)}
						reload={async () => (await getEnvFile(name)).content}
						ondeploy={() => deploy()}
						deploying={deployment.busy}
						onchanged={(changed) => (unsaved.env = changed)}
					/>
				{:catch error}
					<p class="error" role="alert">{error.message}</p>
					{#if canGenerate(error)}
						<p>Cale can generate it with the compose file, from the "Compose file" tab.</p>
					{/if}
				{/await}
			{/key}
		</div>
	{/if}
</Shell>

<style>
	.tabs {
		display: flex;
		flex-wrap: wrap;
		margin: var(--space-3) 0 var(--space-4);
		border-bottom: 1px solid var(--color-line);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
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
