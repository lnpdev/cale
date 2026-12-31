<script lang="ts">
	import { tick } from 'svelte';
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
	import ActionMenu from '#lib/components/ActionMenu.svelte';
	import ContainerList from '#lib/components/ContainerList.svelte';
	import DeploymentPanel from '#lib/components/DeploymentPanel.svelte';
	import FileEditor from '#lib/components/FileEditor.svelte';
	import GenerateFiles from '#lib/components/GenerateFiles.svelte';
	import HistoryList from '#lib/components/HistoryList.svelte';
	import LogView from '#lib/components/LogView.svelte';
	import PageTitle from '#lib/components/PageTitle.svelte';
	import PendingRemoval from '#lib/components/PendingRemoval.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import StateLabel from '#lib/components/StateLabel.svelte';
	import UnusedVolumes from '#lib/components/UnusedVolumes.svelte';
	import { markUnsaved, startRun, watchDeployment } from '#lib/deployment.svelte.ts';
	import { currentMachine, link, listLink, logsLink, stackLink } from '#lib/machine.ts';
	import { watchStacks } from '#lib/stacks.svelte.ts';
	import { mostUrgent } from '#lib/state.ts';
	import type { PageProps } from './$types';

	const TABS = [
		{ id: 'containers', label: 'Containers' },
		{ id: 'logs', label: 'Logs' },
		{ id: 'files', label: 'Files' },
		{ id: 'history', label: 'History' }
	] as const;

	let { data }: PageProps = $props();

	const machine = currentMachine();
	const docker = watchStacks();
	const name = $derived(data.name);
	const stack = $derived(docker.listing?.stacks.find((stack) => stack.name === name));
	const containers = $derived(stack?.containers ?? []);

	const deployment = watchDeployment(() => name, docker.refresh);

	// In the address, so a reload, a shared link or the command palette opens the right one.
	const tab = $derived(
		TABS.find(({ id }) => id === page.url.searchParams.get('tab'))?.id ?? 'containers'
	);

	/** By path, whether each open file has unsaved changes. */
	const unsaved = $state<Record<string, boolean>>({});
	const hasUnsaved = $derived(Object.values(unsaved).some(Boolean));
	/** By path too. Emptied by Svelte when an editor goes away. */
	const editors: Record<string, ReturnType<typeof FileEditor> | null> = {};

	$effect(() => {
		const stack = name;
		markUnsaved(machine, stack, hasUnsaved);
		return () => markUnsaved(machine, stack, false);
	});

	let removing = $state(false);
	let saving = $state(false);
	const locked = $derived(deployment.busy || removing || saving);

	const deployLabel = $derived.by(() => {
		if (containers.length) return hasUnsaved ? 'Save and redeploy' : 'Redeploy';
		return hasUnsaved ? 'Save and deploy' : 'Deploy';
	});

	/** Saves every changed file first, so what is on screen is what gets deployed. */
	async function deploy() {
		if (locked) return;
		saving = true;
		try {
			for (const editor of Object.values(editors)) {
				if (editor && !(await editor.saveChanges())) {
					// The editor tells what went wrong.
					await goto(link(stackLink(name, 'files')), { replace: true, reset: false });
					return;
				}
			}
			// Lets the editors report the save first.
			await tick();
		} finally {
			saving = false;
		}
		startRun(machine, name, 'deploy');
	}

	let forgetError = $state('');

	async function forget() {
		forgetError = '';
		try {
			await forgetStack(name);
			await goto(listLink());
		} catch (cause) {
			forgetError = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
		}
	}

	/** Chosen once, the logs must not jump to another container when a state changes. */
	let defaultLogs = $state('');
	$effect(() => {
		if (!defaultLogs) defaultLogs = mostUrgent(containers)?.name ?? '';
	});
	const logsOf = $derived(page.url.searchParams.get('container') ?? defaultLogs);

	// Files are fetched when their tab is first opened, .env files often hold secrets.
	let filesOpened = $state(false);
	$effect(() => {
		if (tab === 'files') filesOpened = true;
	});

	/** Changing it loads the files again, once new ones were generated. */
	let filesRevision = $state(0);

	function reloadFiles() {
		// The new files can be in another folder, the old paths would stay unsaved forever.
		for (const path of Object.keys(unsaved)) delete unsaved[path];
		filesRevision++;
	}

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
	<PageTitle title={name} showMachine>
		{#if stack}
			<div class="actions">
				{#if containers.some(isActive)}
					<button onclick={() => deployment.run('stop')} disabled={locked}>Stop</button>
					<button onclick={() => deployment.run('restart')} disabled={locked}>Restart</button>
				{:else if containers.length}
					<button onclick={() => deployment.run('start')} disabled={locked}>Start</button>
				{/if}
				{#if containers.length}
					<button onclick={() => deployment.run('update')} disabled={locked}>
						Pull and redeploy
					</button>
				{/if}
				<button class="primary" onclick={deploy} disabled={locked}>
					{deployLabel}
				</button>
				<ActionMenu label="More actions">
					{#if containers.length}
						<button class="danger" onclick={() => (removing = true)} disabled={locked}>
							Remove
						</button>
					{:else}
						<button class="danger" onclick={forget} disabled={locked}>Forget</button>
					{/if}
				</ActionMenu>
			</div>
		{/if}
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

	<nav class="tabs" aria-label="Sections of this stack">
		{#each TABS as { id, label } (id)}
			<a
				href={link(stackLink(name, id === 'containers' ? undefined : id))}
				aria-current={tab === id ? 'page' : undefined}
				data-sveltekit-replacestate
				data-sveltekit-reset="false"
			>
				{label}{id === 'files' && hasUnsaved ? ', unsaved' : ''}
			</a>
		{/each}
	</nav>

	{#if tab === 'containers' || tab === 'logs'}
		{#if tab === 'logs' && logsOf}
			{#if containers.length > 1}
				<nav class="services" aria-label="Container to read the logs of">
					{#each containers as container (container.id)}
						<a
							href={logsLink(machine, container.name, name)}
							title={container.name}
							aria-current={container.name === logsOf ? 'true' : undefined}
							data-sveltekit-replacestate
							data-sveltekit-reset="false"
						>
							<StateLabel state={container.state} text={container.service ?? container.name} />
						</a>
					{/each}
				</nav>
			{/if}
			{#key logsOf}
				<LogView container={logsOf} />
			{/key}
		{:else if containers.length}
			<ContainerList {containers} onchanged={docker.refresh} disabled={locked} stack={name} />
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
	{#if filesOpened}
		<div class="files" hidden={tab !== 'files'}>
			{#key filesRevision}
				<div class="column">
					{#await getComposeFiles(name)}
						<p>Loading compose file...</p>
					{:then files}
						{#each files as file (file.path)}
							<FileEditor
								bind:this={editors[file.path]}
								yaml
								path={file.path}
								content={file.content}
								save={(content, previous) => saveComposeFile(name, file.path, content, previous)}
								reload={() => reloadCompose(file.path)}
								onchanged={(changed) => (unsaved[file.path] = changed)}
							/>
						{/each}
					{:catch error}
						<p class="error" role="alert">{error.message}</p>
						{#if canGenerate(error)}
							<GenerateFiles stack={name} onsaved={reloadFiles} />
						{/if}
					{/await}
				</div>
				<div class="column">
					{#await getEnvFile(name)}
						<p>Loading .env file...</p>
					{:then file}
						<FileEditor
							bind:this={editors[file.path]}
							path={file.path}
							content={file.content}
							save={(content, previous) => saveEnvFile(name, content, previous)}
							reload={async () => (await getEnvFile(name)).content}
							onchanged={(changed) => (unsaved[file.path] = changed)}
						/>
					{:catch error}
						<p class="error" role="alert">{error.message}</p>
						{#if canGenerate(error)}
							<p>Cale can generate it together with the compose file.</p>
						{/if}
					{/await}
				</div>
			{/key}
		</div>
	{/if}
</Shell>

<style>
	.tabs {
		display: flex;
		flex-wrap: wrap;
		margin: var(--space-2) 0 var(--space-3);
		border-bottom: 1px solid var(--color-line);
	}

	.tabs a {
		display: flex;
		align-items: center;
		min-height: 2.5rem;
		padding: 0 1rem;
		border-bottom: 3px solid transparent;
		color: inherit;
		text-decoration: none;
	}

	.tabs a[aria-current] {
		border-bottom-color: var(--color-accent);
		font-weight: 600;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	button {
		min-height: 2.375rem;
		padding: 0 0.875rem;
		border: 1px solid var(--color-edge);
		border-radius: var(--radius);
		background: none;
		cursor: pointer;
	}

	button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	button:hover,
	.tabs a:hover {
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

	.danger {
		width: 100%;
		border: 0;
		color: var(--color-fault);
		text-align: left;
	}

	.services {
		display: flex;
		flex-wrap: wrap;
		gap: 0.375rem;
	}

	.services a {
		padding: 0.25rem 0.75rem;
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
		color: inherit;
		text-decoration: none;
	}

	.services a:hover {
		background: var(--color-zinc);
	}

	.services a[aria-current] {
		border-color: var(--color-ink);
		background: var(--color-zinc);
		font-weight: 600;
	}

	.files:not([hidden]) {
		display: grid;
		grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
		gap: var(--space-4);
	}

	.column {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		align-content: start;
		gap: var(--space-4);
	}

	@media (max-width: 60rem) {
		.files:not([hidden]) {
			grid-template-columns: minmax(0, 1fr);
		}
	}

	p {
		color: var(--color-muted);
	}

	.error {
		color: var(--color-fault);
		overflow-wrap: anywhere;
	}
</style>
