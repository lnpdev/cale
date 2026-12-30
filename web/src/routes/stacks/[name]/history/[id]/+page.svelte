<script lang="ts">
	import { goto } from '$app/navigation';
	import { ApiError, getHistoryDetails, rollBack } from '#lib/api.ts';
	import CodeEditor from '#lib/components/CodeEditor.svelte';
	import HistoryStatus from '#lib/components/HistoryStatus.svelte';
	import PageTitle from '#lib/components/PageTitle.svelte';
	import Shell from '#lib/components/Shell.svelte';
	import { ACTION_LABELS, formatDate, formatDuration } from '#lib/history.ts';
	import { link } from '#lib/machine.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const back = $derived({
		href: `/stacks/${encodeURIComponent(data.name)}?tab=history`,
		label: `History of ${data.name}`
	});

	let pending = $state(false);
	let rollbackError = $state('');

	async function restore(id: number, date: string) {
		if (pending || !confirm(`Roll back ${data.name} to the version of ${date}?`)) return;
		pending = true;
		rollbackError = '';
		try {
			await rollBack(data.name, id);
			// The page of the stack shows how it goes.
			await goto(link(back.href));
		} catch (cause) {
			rollbackError = cause instanceof ApiError ? cause.message : 'Something went wrong, try again';
		} finally {
			pending = false;
		}
	}
</script>

<svelte:head>
	<title>Deployment of {data.name} | Cale</title>
</svelte:head>

<Shell username={data.user.username} problem="" onretry={() => {}}>
	{#await getHistoryDetails(data.name, data.id)}
		<PageTitle title="Deployment" {back} />
		<p>Loading deployment...</p>
	{:then entry}
		{@const date = formatDate(entry.started_at)}
		<PageTitle title={date} {back} showMachine>
			{#if entry.status === 'succeeded'}
				<button onclick={() => restore(entry.id, date)} disabled={pending}>
					Roll back to this version
				</button>
			{/if}
		</PageTitle>

		{#if rollbackError}
			<p class="error" role="alert">{rollbackError}</p>
		{/if}
		{#if entry.status === 'succeeded'}
			<p class="note">
				Rolling back restores these files and images, then redeploys. Data in volumes does not change.
			</p>
		{/if}

		<dl>
			<dt>Result</dt>
			<dd><HistoryStatus {entry} /></dd>
			<dt>Action</dt>
			<dd>{ACTION_LABELS[entry.action]}</dd>
			<dt>By</dt>
			<dd>{entry.username}</dd>
			{#if entry.finished_at !== null}
				<dt>Duration</dt>
				<dd>{formatDuration(entry)}</dd>
			{/if}
		</dl>

		{#each entry.compose as file (file.path)}
			<section>
				<h2>Compose file</h2>
				<p>{file.path}</p>
				<CodeEditor content={file.content} label={file.path} yaml readonly />
			</section>
		{/each}

		{#each entry.env as file (file.path)}
			<section>
				<h2>Environment</h2>
				<p>{file.path}, saved encrypted. Values are hidden.</p>
				{#if file.variables}
					<ul>
						{#each file.variables as variable}
							<li><code>{variable}</code></li>
						{:else}
							<li>No variables</li>
						{/each}
					</ul>
				{:else}
					<p class="error">This file cannot be decrypted, the key of Cale has changed.</p>
				{/if}
			</section>
		{/each}

		{#if entry.images.length}
			<section>
				<h2>Images</h2>
				<p>The exact versions used by each service.</p>
				<dl>
					{#each entry.images as { service, image, image_id, digest } (service)}
						<dt>{service}</dt>
						<dd>
							{image}
							<code class="version">{digest ?? `Built on this machine, ${image_id}`}</code>
						</dd>
					{/each}
				</dl>
			</section>
		{/if}

		{#if entry.log}
			<section>
				<h2>Output</h2>
				<pre>{entry.log}</pre>
			</section>
		{/if}
	{:catch error}
		<PageTitle title="Deployment" {back} />
		<p class="error" role="alert">{error.message}</p>
	{/await}
</Shell>

<style>
	section {
		margin-top: var(--space-5);
	}

	h2 {
		font-size: 1.375rem;
		font-weight: 600;
	}

	p {
		color: var(--color-muted);
		overflow-wrap: anywhere;
	}

	section p {
		margin-bottom: var(--space-2);
	}

	dl {
		display: grid;
		grid-template-columns: 8rem minmax(0, 1fr);
		border-top: 1px solid var(--color-line);
	}

	dt,
	dd {
		padding: 0.625rem 0;
		border-bottom: 1px solid var(--color-line);
		overflow-wrap: anywhere;
	}

	dt {
		padding-right: var(--space-2);
		color: var(--color-muted);
	}

	.version {
		display: block;
		color: var(--color-muted);
		font-size: 0.875rem;
	}

	ul,
	pre {
		padding: var(--space-2) 1rem;
		border: 1px solid var(--color-line);
		border-radius: var(--radius);
		list-style: none;
	}

	pre {
		max-height: 24rem;
		overflow-y: auto;
		margin-top: var(--space-2);
		font-size: 0.875rem;
		line-height: 1.6;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}

	button {
		min-height: 2.5rem;
		padding: 0 1rem;
		border: 0;
		border-radius: var(--radius);
		background: var(--color-accent);
		color: var(--color-on-accent);
		font-weight: 600;
		cursor: pointer;
	}

	button:hover {
		background: var(--color-accent-hover);
	}

	button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	.note {
		margin-bottom: var(--space-3);
	}

	.error {
		color: var(--color-fault);
	}
</style>
